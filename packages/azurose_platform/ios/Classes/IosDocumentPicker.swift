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
/// UIKit can lose the end of a pick: a fast swipe may skip `presentationControllerDidDismiss`,
/// and a picker process that crashes sends nothing at all. Dart would then wait forever, so an
/// open pick also checks once a second whether its picker is still on screen.
///
/// Main thread only.
final class IosDocumentPicker: NSObject, UIDocumentPickerDelegate,
    UIAdaptivePresentationControllerDelegate, @unchecked Sendable
{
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
        var completion: Completion?
        /// UIKit reported the presentation as finished, or the picker's view got a window.
        var reachedScreen = false
        /// Checks in a row that did not find the picker on screen.
        var missedChecks = 0

        init(request: Request, picker: UIDocumentPickerViewController, completion: @escaping Completion) {
            self.request = request
            self.picker = picker
            self.completion = completion
        }
    }

    private static let checkInterval: TimeInterval = 1
    /// A picker that has not appeared after this many checks is closed.
    private static let notShownChecks = 5
    /// A picker that left the screen may still be copying the picked files, which takes minutes
    /// for a large album from a slow provider.
    private static let copyChecks = 900
    /// A folder pick copies nothing, so its answer comes at once.
    private static let folderChecks = 10
    /// Lets files that are already on their way win over the end of a swipe.
    private static let swipeGrace: TimeInterval = 0.5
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
        if picks.contains(where: { Self.isPresented($0.picker) }) {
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
        picker.presentationController?.delegate = self
        let pick = Pick(request: request, picker: picker, completion: completion)
        picks.append(pick)
        let label = request.label
        IosDiagnostics.note("\(label): opening")
        presenter.present(picker, animated: true) {
            pick.reachedScreen = true
            IosDiagnostics.note("\(label): shown")
        }
        if !Self.isPresented(picker) {
            end(pick, .failure(.noPresenter("Unable to present the document picker.")))
            return
        }
        scheduleCheck(pick)
    }

    // MARK: - Watching an open pick

    private static func isPresented(_ picker: UIDocumentPickerViewController) -> Bool {
        picker.presentingViewController != nil
    }

    private func scheduleCheck(_ pick: Pick) {
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.checkInterval) { [weak self] in
            self?.check(pick)
        }
    }

    private func check(_ pick: Pick) {
        guard pick.completion != nil else { return }
        if Self.isPresented(pick.picker) {
            if pick.picker.viewIfLoaded?.window != nil {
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
        } else {
            pick.missedChecks += 1
            if pick.missedChecks == 1 {
                IosDiagnostics.note("\(pick.request.label): closed, waiting for its answer")
            }
            if pick.missedChecks >= (pick.request.asCopy ? Self.copyChecks : Self.folderChecks) {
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

    private func endAfterSwipe(_ pick: Pick) {
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.swipeGrace) { [weak self] in
            self?.end(pick, .success([]))
        }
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

    // MARK: - UIAdaptivePresentationControllerDelegate

    func presentationControllerWillDismiss(_ presentationController: UIPresentationController) {
        // A fast swipe may never reach `presentationControllerDidDismiss`.
        guard let pick = openPick(for: presentationController.presentedViewController),
              let transition = pick.picker.transitionCoordinator
        else { return }
        transition.animate(alongsideTransition: nil) { [weak self] context in
            if !context.isCancelled {
                self?.endAfterSwipe(pick)
            }
        }
    }

    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
        guard let pick = openPick(for: presentationController.presentedViewController) else { return }
        endAfterSwipe(pick)
    }
}
