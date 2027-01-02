/// Music shared into Azurose from another iOS app, such as Files (Share → Azurose).
///
/// The Swift plugin copies the files into the app's Documents folder; this widget scans that
/// folder and says so when nothing could be added. The scan banner covers the rest.
library;

import 'dart:async';

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_documents.dart';
import 'package:azurose/core/platform/ios_platform.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Listens for shared files while the app runs; does nothing on other platforms.
class IosSharedFiles extends ConsumerStatefulWidget {
  const IosSharedFiles({required this.child, super.key});

  final Widget child;

  @override
  ConsumerState<IosSharedFiles> createState() => _IosSharedFilesState();
}

class _IosSharedFilesState extends ConsumerState<IosSharedFiles> {
  late final bool _isIos = ref.read(capabilitiesProvider).isIos;

  @override
  void initState() {
    super.initState();
    if (_isIos) {
      IosPlatform.onSharedFiles(_scan);
      // The files the app was started with.
      unawaited(_scan());
    }
  }

  @override
  void dispose() {
    if (_isIos) {
      IosPlatform.onSharedFiles(null);
    }
    super.dispose();
  }

  Future<void> _scan() async {
    try {
      final List<String>? files = await IosPlatform.takeIosSharedFiles();
      if (mounted && files != null && files.isNotEmpty) {
        await scanIosDocuments(ref.read(bridgeProvider));
      }
    } on Object catch (error) {
      debugPrint('IosSharedFiles failed: $error');
      if (mounted) {
        ref
            .read(actionSnackBarProvider)
            .show(
              SnackMessage(
                text: AppLocalizations.of(context).libraryAddFilesFailed,
                isError: true,
              ),
            );
      }
    }
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
