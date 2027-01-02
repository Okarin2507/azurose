/// One PEQ band editor (UX_SPEC §4.8): a table row on wide windows, an expandable card
/// on compact. Fields commit on submit/focus loss, clamped to the Rust core ranges.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The editor for one band of the draft profile.
class PeqBandEditor extends StatefulWidget {
  const PeqBandEditor({
    required this.index,
    required this.band,
    required this.onChanged,
    required this.onRemove,
    this.enabled = true,
    super.key,
  });

  /// Zero-based band position (shown one-based).
  final int index;
  final PeqBand band;
  final ValueChanged<PeqBand> onChanged;
  final VoidCallback onRemove;

  /// False while bit-perfect (direct) output is active (D-28): every field renders
  /// disabled and commits/removal are refused, values stay readable.
  final bool enabled;

  @override
  State<PeqBandEditor> createState() => _PeqBandEditorState();
}

class _PeqBandEditorState extends State<PeqBandEditor> {
  late final TextEditingController _freq = TextEditingController(
    text: _plain(widget.band.freq),
  );
  late final TextEditingController _gain = TextEditingController(
    text: _plain(widget.band.gain),
  );
  late final TextEditingController _q = TextEditingController(
    text: _plain(widget.band.q),
  );
  late final FocusNode _freqFocus = FocusNode();
  late final FocusNode _gainFocus = FocusNode();
  late final FocusNode _qFocus = FocusNode();

  @override
  void initState() {
    super.initState();
    for (final FocusNode node in <FocusNode>[_freqFocus, _gainFocus, _qFocus]) {
      node.addListener(_commitOnBlur);
    }
  }

  @override
  void didUpdateWidget(PeqBandEditor oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.enabled) {
      if (_freqFocus.hasFocus) {
        _freqFocus.unfocus();
      }
      if (_gainFocus.hasFocus) {
        _gainFocus.unfocus();
      }
      if (_qFocus.hasFocus) {
        _qFocus.unfocus();
      }
    }
    // Sync fields a profile switch changed underneath us, but never the field being edited
    // while enabled; disabling always reverts uncommitted text.
    if ((!widget.enabled || !_freqFocus.hasFocus) &&
        _freq.text != _plain(widget.band.freq)) {
      _freq.text = _plain(widget.band.freq);
    }
    if ((!widget.enabled || !_gainFocus.hasFocus) &&
        _gain.text != _plain(widget.band.gain)) {
      _gain.text = _plain(widget.band.gain);
    }
    if ((!widget.enabled || !_qFocus.hasFocus) &&
        _q.text != _plain(widget.band.q)) {
      _q.text = _plain(widget.band.q);
    }
    // The sync above is done: this State now edits the band it was handed (possibly the
    // next band after a removal), so blur commits must work again.
    _suppressCommit = false;
  }

  @override
  void dispose() {
    _freq.dispose();
    _gain.dispose();
    _q.dispose();
    _freqFocus.dispose();
    _gainFocus.dispose();
    _qFocus.dispose();
    super.dispose();
  }

  /// Set by [_removeBand]: unfocusing the fields must not commit half-typed text into
  /// the band that shifts into this editor's index.
  bool _suppressCommit = false;

  void _commitOnBlur() {
    if (_suppressCommit) {
      return;
    }
    if (!_freqFocus.hasFocus && !_gainFocus.hasFocus && !_qFocus.hasFocus) {
      _commit();
    }
  }

  void _removeBand() {
    if (!widget.enabled) {
      return;
    }
    _suppressCommit = true;
    _freqFocus.unfocus();
    _gainFocus.unfocus();
    _qFocus.unfocus();
    widget.onRemove();
  }

  double? _parse(TextEditingController controller) =>
      double.tryParse(controller.text.trim().replaceAll(',', '.'));

  void _commit() {
    if (!widget.enabled) {
      return;
    }
    final double? freq = _parse(_freq);
    final double? gain = _parse(_gain);
    final double? q = _parse(_q);
    final PeqBand next = widget.band.copyWith(
      freq: freq == null ? widget.band.freq : clampDouble(freq, 20, 20000),
      gain: gain == null ? widget.band.gain : clampDouble(gain, -24, 24),
      q: q == null ? widget.band.q : clampDouble(q, 0.1, 20),
    );
    if (next != widget.band) {
      widget.onChanged(next);
    }
  }

  Widget _typeField(AppLocalizations l10n, {required bool showLabel}) {
    return DropdownMenu<PeqFilterType>(
      key: ValueKey<PeqFilterType>(widget.band.filterType),
      initialSelection: widget.band.filterType,
      enabled: widget.enabled,
      requestFocusOnTap: false,
      enableSearch: false,
      label: showLabel ? Text(l10n.settingsPeqType) : null,
      dropdownMenuEntries: PeqFilterType.values
          .map(
            (PeqFilterType type) => DropdownMenuEntry<PeqFilterType>(
              value: type,
              label: _filterLabel(l10n, type),
            ),
          )
          .toList(growable: false),
      onSelected: (PeqFilterType? type) {
        if (type != null && widget.enabled) {
          widget.onChanged(widget.band.copyWith(filterType: type));
        }
      },
    );
  }

  Widget _numberField({
    required TextEditingController controller,
    required FocusNode focusNode,
    required String label,
    required bool showLabel,
    required bool enabled,
  }) => TextField(
    controller: controller,
    focusNode: focusNode,
    enabled: enabled && widget.enabled,
    keyboardType: const TextInputType.numberWithOptions(decimal: true),
    textInputAction: TextInputAction.done,
    decoration: InputDecoration(
      labelText: showLabel ? label : null,
      isDense: true,
    ),
    onSubmitted: (_) => _commit(),
  );

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        // The wide row's fixed columns need ~668 dp; below that, the card.
        if (constraints.maxWidth < 680) {
          return _compactCard(l10n);
        }
        return _wideRow(l10n);
      },
    );
  }

  Widget _wideRow(AppLocalizations l10n) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
      child: Row(
        children: <Widget>[
          SizedBox(
            width: 72,
            child: Text(
              l10n.settingsPeqBand(widget.index + 1),
              style: Theme.of(context).textTheme.bodyMedium,
            ),
          ),
          Switch(
            value: widget.band.enabled,
            onChanged: widget.enabled
                ? (bool value) =>
                      widget.onChanged(widget.band.copyWith(enabled: value))
                : null,
          ),
          const SizedBox(width: 8),
          SizedBox(width: 168, child: _typeField(l10n, showLabel: false)),
          const SizedBox(width: 8),
          SizedBox(
            width: 104,
            child: _numberField(
              controller: _freq,
              focusNode: _freqFocus,
              label: l10n.settingsPeqFrequency,
              showLabel: false,
              enabled: true,
            ),
          ),
          const SizedBox(width: 8),
          SizedBox(
            width: 84,
            child: _numberField(
              controller: _gain,
              focusNode: _gainFocus,
              label: l10n.settingsPeqGain,
              showLabel: false,
              enabled: widget.band.filterType.usesGain,
            ),
          ),
          const SizedBox(width: 8),
          SizedBox(
            width: 76,
            child: _numberField(
              controller: _q,
              focusNode: _qFocus,
              label: l10n.settingsPeqQ,
              showLabel: false,
              enabled: true,
            ),
          ),
          IconButton(
            icon: const Icon(AzuroseIcons.close),
            tooltip: l10n.settingsPeqRemoveBand,
            onPressed: widget.enabled ? _removeBand : null,
          ),
        ],
      ),
    );
  }

  Widget _compactCard(AppLocalizations l10n) {
    return ExpansionTile(
      title: Text(l10n.settingsPeqBand(widget.index + 1)),
      subtitle: Text(_filterLabel(l10n, widget.band.filterType)),
      trailing: IconButton(
        icon: const Icon(AzuroseIcons.close),
        tooltip: l10n.settingsPeqRemoveBand,
        onPressed: widget.enabled ? _removeBand : null,
      ),
      children: <Widget>[
        SwitchListTile(
          title: Text(l10n.settingsPeqEnableBand),
          value: widget.band.enabled,
          onChanged: widget.enabled
              ? (bool value) =>
                    widget.onChanged(widget.band.copyWith(enabled: value))
              : null,
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
          child: _typeField(l10n, showLabel: true),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Expanded(
                child: _numberField(
                  controller: _freq,
                  focusNode: _freqFocus,
                  label: l10n.settingsPeqFrequency,
                  showLabel: true,
                  enabled: true,
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: _numberField(
                  controller: _gain,
                  focusNode: _gainFocus,
                  label: l10n.settingsPeqGain,
                  showLabel: true,
                  enabled: widget.band.filterType.usesGain,
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: _numberField(
                  controller: _q,
                  focusNode: _qFocus,
                  label: l10n.settingsPeqQ,
                  showLabel: true,
                  enabled: true,
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}

String _filterLabel(AppLocalizations l10n, PeqFilterType type) =>
    switch (type) {
      PeqFilterType.pk => l10n.settingsPeqFilterPk,
      PeqFilterType.lsq => l10n.settingsPeqFilterLsq,
      PeqFilterType.hsq => l10n.settingsPeqFilterHsq,
      PeqFilterType.lp => l10n.settingsPeqFilterLp,
      PeqFilterType.hp => l10n.settingsPeqFilterHp,
    };

/// Formats a band value for its field without losing precision (1.41 must not become 1.4,
/// or committing an untouched field would silently change the band).
String _plain(double value) {
  if (value == value.roundToDouble()) {
    return '${value.toInt()}';
  }
  String text = value.toStringAsFixed(2);
  while (text.endsWith('0')) {
    text = text.substring(0, text.length - 1);
  }
  return text.endsWith('.') ? text.substring(0, text.length - 1) : text;
}
