/// One obscured API-key field for the Online sources expander; commits on submit or
/// focus loss, with the key-state helper text underneath (UX_SPEC §6.2 group 6).
library;

import 'package:material_ui/material_ui.dart';

/// An obscured text field for a service API key.
class SettingsApiKeyField extends StatefulWidget {
  const SettingsApiKeyField({
    required this.label,
    required this.value,
    required this.helper,
    required this.onCommit,
    super.key,
  });

  /// The field label (the service's key name).
  final String label;

  /// The currently stored key (may be empty).
  final String value;

  /// Key-state helper text ("Using your key", "Using the built-in key", "Needs a key").
  final String helper;

  /// Called with the trimmed text when the field commits a changed value.
  final ValueChanged<String> onCommit;

  @override
  State<SettingsApiKeyField> createState() => _SettingsApiKeyFieldState();
}

class _SettingsApiKeyFieldState extends State<SettingsApiKeyField> {
  late final TextEditingController _controller = TextEditingController(
    text: widget.value,
  );
  final FocusNode _focusNode = FocusNode();

  @override
  void initState() {
    super.initState();
    _focusNode.addListener(() {
      if (!_focusNode.hasFocus) {
        _commit();
      }
    });
  }

  @override
  void didUpdateWidget(SettingsApiKeyField oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!_focusNode.hasFocus && _controller.text != widget.value) {
      _controller.text = widget.value;
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    _focusNode.dispose();
    super.dispose();
  }

  void _commit() {
    if (_controller.text != widget.value) {
      widget.onCommit(_controller.text.trim());
    }
  }

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 4, 16, 12),
      child: TextField(
        controller: _controller,
        focusNode: _focusNode,
        obscureText: true,
        textInputAction: TextInputAction.done,
        decoration: InputDecoration(
          labelText: widget.label,
          helperText: widget.helper,
        ),
        onSubmitted: (_) => _commit(),
      ),
    );
  }
}
