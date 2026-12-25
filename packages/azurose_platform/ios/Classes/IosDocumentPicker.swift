import Dispatch
import Foundation
import UIKit
import UniformTypeIdentifiers

/// Why a pick ended without files. `code` is the `PlatformException` code Dart sees.
enum IosPickerError: Error {
    case busy
    case noPresenter(String)
    /// The picker was presented but never reached the screen.
    case notShown
    /// The picker closed, but iOS never said what was picked.
    case noAnswer
    /// Folders were picked, but iOS granted access to none of them.
    case accessDenied
    /// Files were picked, but none could be stored in `Documents/`.
    case importFailed
    /// None of the picked files has a format the library scans.
    case unsupportedFiles

    var code: String {
        switch self {
        case .busy:
            return "picker_busy"
        case .noPresenter:
            return "no_presenter"
        case .notShown:
            return "picker_not_shown"
        case .noAnswer:
            return "picker_no_answer"
        case .accessDenied:
            return "access_denied"
        case .importFailed:
            return "import_failed"
        case .unsupportedFiles:
            return "unsupported_files"
        }
    }

    var message: String {
        switch self {
        case .busy:
            return "A document picker is already open."
        case .noPresenter(let detail):
            return detail
        case .notShown:
            return "iOS did not show the document picker."
        case .noAnswer:
            return "The document picker closed without an answer."
        case .accessDenied:
            return "iOS did not grant access to the picked folder."
        case .importFailed:
            return "The picked files could not be copied into the app's Documents folder."
        case .unsupportedFiles:
            return "None of the picked files is a supported audio file."
        }
    }
}

/// Presents `UIDocumentPickerViewController` and ends every pick exactly once (WP9.6).
///
/// UIKit can lose the end of a pick when the out-of-process document browser crashes or drops a
/// swipe dismissal. Dart would then wait forever, so an open pick also checks once a second
/// whether its picker is still on screen. Never overwrite `picker.presentationController?.delegate`:
/// `UIDocumentPickerViewController` relies on its own presentation delegate to coordinate the
/// remote document browser, and replacing it can freeze the sheet or swallow `didPickDocumentsAt`.
///
/// Main thread only.
final class IosDocumentPicker: NSObject, UIDocumentPickerDelegate, @unchecked Sendable {
    static let shared = IosDocumentPicker()

    /// Receives the picked URLs, empty when the user cancelled.
    typealias Completion = (Result<[URL], IosPickerError>) -> Void

    struct Request {
        /// Name in the diagnostics log.
        let label: String
        let types: [UTType]
        /// Files come as temporary copies; folders can only be opened in place.
        let asCopy: Bool
        let multiple: Bool
    }

    private final class Pick {
        let request: Request
        let picker: UIDocumentPickerViewController
        weak var presenter: UIViewController?
        var completion: Completion?
        /// UIKit reported the presentation as finished, or the sheet appeared on screen.
        var reachedScreen = false
        /// True when `present`'s completion ran ("shown") even though neither `picker` nor
        /// `presenter` reports a presented VC (for example a container wrapper hosting the sheet
        /// in another window). In that case UIKit cannot tell us when the sheet closes.
        var hostedExternally = false
        /// Checks in a row that did not find the picker on screen.
        var missedChecks = 0

        init(
            request: Request,
            picker: UIDocumentPickerViewController,
            presenter: UIViewController,
            completion: @escaping Completion
        ) {
            self.request = request
            self.picker = picker
            self.presenter = presenter
            self.completion = completion
        }
    }

    private static let checkInterval: TimeInterval = 1
    /// A picker that has not appeared after this many checks is closed.
    private static let notShownChecks = 5
    /// A picker that left the screen may still be copying the picked files when `asCopy` is true,
    /// which takes minutes for a large album from a slow provider.
    private static let copyChecks = 900
    /// An in-place pick (`asCopy == false`) copies nothing inside the picker, so its answer comes
    /// right away; waiting only a few seconds frees the button if iOS dropped the callback.
    private static let inPlaceChecks = 4
    /// The picker runs in another process that can answer after its sheet closed; releasing the
    /// controller before that crashes the app on iOS 18 and older.
    private static let retention: TimeInterval = 30

    private var picks: [Pick] = []

    private override init() {
        super.init()
    }

    func present(
        _ request: Request,
        from presenter: UIViewController,
        completion: @escaping Completion
    ) {
        // Only a picker the user can see blocks the next one: a pick whose sheet is gone must
        // never leave the "Add music" button dead.
        if picks.contains(where: { Self.isShowing($0) }) {
            IosDiagnostics.note("\(request.label): refused, another picker is open")
            completion(.failure(.busy))
            return
        }
        if presenter.isBeingDismissed
            || presenter.presentedViewController != nil
            || presenter.viewIfLoaded?.window == nil
        {
            IosDiagnostics.note("\(request.label): refused, the screen cannot present right now")
            completion(.failure(.noPresenter("Active view controller cannot present the document picker right now.")))
            return
        }
        let picker = UIDocumentPickerViewController(
            forOpeningContentTypes: request.types,
            asCopy: request.asCopy
        )
        picker.allowsMultipleSelection = request.multiple
        picker.delegate = self
        let pick = Pick(request: request, picker: picker, presenter: presenter, completion: completion)
        picks.append(pick)
        let label = request.label
        let presenterName = String(describing: type(of: presenter))
        IosDiagnostics.note(
            "\(label): opening (asCopy=\(request.asCopy), multiple=\(request.multiple), "
                + "types=\(request.types.count), presenter=\(presenterName))"
        )
        // Do NOT check `picker.presentingViewController` synchronously right after `present`:
        // wrappers such as LiveContainer's "Fix File Picker" (and asynchronous presentation hooks)
        // defer presentation or present a proxy controller while still delivering results to
        // `picker.delegate`. Let `check(_:)` watch the presentation instead.
        presenter.present(picker, animated: true) { [weak presenter] in
            pick.reachedScreen = true
            pick.missedChecks = 0
            let pickerPresented = picker.presentingViewController != nil || picker.viewIfLoaded?.window != nil
            let presenterHasModal = presenter?.presentedViewController != nil
            if !pickerPresented && !presenterHasModal {
                pick.hostedExternally = true
            }
            IosDiagnostics.note(
                "\(label): shown (pickerPresented=\(pickerPresented), "
                    + "presenterHasModal=\(presenterHasModal), external=\(pick.hostedExternally))"
            )
        }
        scheduleCheck(pick)
    }

    // MARK: - Watching an open pick

    /// True while either the picker itself or a proxy modal presented on `presenter` (e.g.
    /// LiveContainer's Fix File Picker wrapper) is still on screen.
    private static func isShowing(_ pick: Pick) -> Bool {
        pick.picker.presentingViewController != nil
            || pick.picker.viewIfLoaded?.window != nil
            || pick.presenter?.presentedViewController != nil
    }

    private func scheduleCheck(_ pick: Pick) {
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.checkInterval) { [weak self] in
            self?.check(pick)
        }
    }

    private func check(_ pick: Pick) {
        guard pick.completion != nil else { return }
        if Self.isShowing(pick) {
            if pick.picker.viewIfLoaded?.window != nil || pick.presenter?.presentedViewController != nil {
                pick.reachedScreen = true
                pick.missedChecks = 0
            } else if !pick.reachedScreen {
                pick.missedChecks += 1
                if pick.missedChecks >= Self.notShownChecks {
                    pick.picker.presentingViewController?.dismiss(animated: false, completion: nil)
                    end(pick, .failure(.notShown))
                    return
                }
            }
        } else if !pick.reachedScreen {
            pick.missedChecks += 1
            if pick.missedChecks >= Self.notShownChecks {
                end(pick, .failure(.notShown))
                return
            }
        } else if pick.hostedExternally {
            // An external host (such as LiveContainer) owns the sheet in another window, so
            // wait for the delegate callback without cutting the user off after 4 seconds.
            pick.missedChecks += 1
            if pick.missedChecks >= Self.copyChecks {
                end(pick, .failure(.noAnswer))
                return
            }
        } else {
            pick.missedChecks += 1
            if pick.missedChecks == 1 {
                IosDiagnostics.note("\(pick.request.label): closed, waiting for its answer")
            }
            if pick.missedChecks >= (pick.request.asCopy ? Self.copyChecks : Self.inPlaceChecks) {
                end(pick, .failure(.noAnswer))
                return
            }
        }
        scheduleCheck(pick)
    }

    private func openPick(for controller: UIViewController) -> Pick? {
        picks.first { $0.picker === controller }
    }

    private func end(_ pick: Pick, _ outcome: Result<[URL], IosPickerError>) {
        guard let completion = pick.completion else { return }
        pick.completion = nil
        picks.removeAll { $0 === pick }
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.retention) {
            withExtendedLifetime(pick) {}
        }
        switch outcome {
        case .success(let urls):
            let result = urls.isEmpty ? "cancelled" : "picked \(urls.count) item(s)"
            IosDiagnostics.note("\(pick.request.label): \(result)")
        case .failure(let error):
            IosDiagnostics.note("\(pick.request.label): failed, \(error.code)")
        }
        completion(outcome)
    }

    // MARK: - UIDocumentPickerDelegate

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let pick = openPick(for: controller) else {
            IosDiagnostics.note("a finished picker still returned \(urls.count) item(s), ignored")
            return
        }
        end(pick, .success(urls))
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        guard let pick = openPick(for: controller) else { return }
        end(pick, .success([]))
    }
}
