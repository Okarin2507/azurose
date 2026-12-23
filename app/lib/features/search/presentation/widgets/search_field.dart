/// The Compact search field (UX_SPEC §2.5, §4.5): the official `SearchBar`
/// with its clear button. Dumb: every value and callback arrives from the
/// layout, which owns the shared query state and the field keys.
library;

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The page-owned search field (compact/touch widths).
class SearchField extends StatelessWidget {
  const SearchField({
    required this.controller,
    required this.focusNode,
    required this.hintText,
    required this.closeTooltip,
    required this.onChanged,
    required this.onSubmitted,
    required this.onClear,
    super.key,
  });

  final TextEditingController controller;
  final FocusNode focusNode;
  final String hintText;

  /// Tooltip of the clear (×) button.
  final String closeTooltip;
  final ValueChanged<String> onChanged;
  final ValueChanged<String> onSubmitted;
  final VoidCallback onClear;

  @override
  Widget build(BuildContext context) {
    return SearchBar(
      controller: controller,
      focusNode: focusNode,
      hintText: hintText,
      leading: const Icon(AzuroseIcons.search),
      trailing: <Widget>[
        ListenableBuilder(
          listenable: controller,
          builder: (BuildContext context, Widget? _) => controller.text.isEmpty
              ? const SizedBox.shrink()
              // Part of the field: clearing keeps the focus and the keyboard.
              : TextFieldTapRegion(
                  child: IconButton(
                    icon: const Icon(AzuroseIcons.close),
                    tooltip: closeTooltip,
                    onPressed: onClear,
                  ),
                ),
        ),
      ],
      onChanged: onChanged,
      onSubmitted: onSubmitted,
      textInputAction: TextInputAction.search,
    );
  }
}
