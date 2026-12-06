package dev.okarin.rustygrade.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.rustygrade.ui.LocalEnv
import dev.okarin.rustygrade.ui.components.AppButton
import dev.okarin.rustygrade.ui.components.AppChip
import dev.okarin.rustygrade.ui.components.AppDivider
import dev.okarin.rustygrade.ui.components.AppTextField
import dev.okarin.rustygrade.ui.components.ConfirmDialog
import dev.okarin.rustygrade.ui.components.EmptyMessage
import dev.okarin.rustygrade.ui.components.ScreenHeader
import dev.okarin.rustygrade.ui.components.SectionTitle
import dev.okarin.rustygrade.ui.components.formatDuration
import dev.okarin.rustygrade.ui.components.pluralCount
import dev.okarin.rustygrade.ui.icons.AppIcons
import dev.okarin.rustygrade.ui.io
import dev.okarin.rustygrade.ui.theme.AppColors
import dev.okarin.rustygrade.ui.theme.AppRadii
import dev.okarin.rustygrade.ui.theme.AppType
import dev.okarin.rustygrade.ui.theme.Dimens
import dev.okarin.rustygrade.ui.theme.Space
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.delay
import uniffi.rustygrade_ffi.SmartFieldInfo
import uniffi.rustygrade_ffi.SmartPlaylistInfo
import uniffi.rustygrade_ffi.SmartPreview
import uniffi.rustygrade_ffi.SmartRuleInfo
import uniffi.rustygrade_ffi.SortOption
import uniffi.rustygrade_ffi.smartFields
import uniffi.rustygrade_ffi.smartSorts

/** Fields whose value is a number (digits keyboard). */
private val NumericFields = setOf("bits", "rate", "year", "duration", "plays", "played", "added")

private const val PreviewRows = 10

private fun blankDraft() = SmartPlaylistInfo(
    id = 0L, name = "", matchAll = true, rules = emptyList(), sort = "album", limit = 0u,
)

/**
 * Create (`id == 0`) or edit a smart playlist: name, match all/any, rule cards, sort and limit,
 * with a live preview of the matching tracks.
 */
@Composable
fun SmartPlaylistEditorScreen(id: Long) {
    val env = LocalEnv.current
    val snapshot by env.collections.collections.collectAsStateWithLifecycle()
    val fields by produceState(emptyList<SmartFieldInfo>()) { value = io { smartFields() } }
    val sorts by produceState(emptyList<SortOption>()) { value = io { smartSorts() } }
    val sortOptions = remember(sorts) { sorts.map { it.key to it.label } }

    // Saveable: rotating the device must not throw away unsaved edits.
    var saving by rememberSaveable(id) { mutableStateOf(false) }
    var draft by rememberSaveable(id, stateSaver = SmartDraftSaver) {
        mutableStateOf<SmartPlaylistInfo?>(if (id == 0L) blankDraft() else null)
    }
    LaunchedEffect(id, snapshot) {
        if (draft == null) draft = snapshot?.smart?.firstOrNull { it.id == id }?.copy()
    }
    val current = draft
    val missing = current == null && snapshot != null

    var preview by remember { mutableStateOf<SmartPreview?>(null) }
    var previewFailed by remember { mutableStateOf(false) }
    // The name does not affect the matches, so leave it out of the key. Remembered so a recompose
    // (a keystroke in the name field is not part of it) never restarts the preview effect.
    val previewKey = remember(current) { current?.copy(name = "") }
    LaunchedEffect(previewKey) {
        val d = previewKey ?: return@LaunchedEffect
        delay(250)
        try {
            preview = io { env.engine.smartPreview(d) }
            previewFailed = false
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            previewFailed = true
        }
    }

    var confirmDelete by rememberSaveable { mutableStateOf(false) }

    Column(Modifier.fillMaxSize()) {
        ScreenHeader(if (id == 0L) "New smart playlist" else "Edit smart playlist", onBack = { env.nav.pop() })
        when {
            missing -> EmptyMessage("Playlist not found")
            current == null -> EmptyMessage("Loading…")
            else -> Column(
                Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(horizontal = Space.L, vertical = Dimens.RowPadV),
                verticalArrangement = Arrangement.spacedBy(Space.M),
            ) {
                SectionTitle("Name")
                AppTextField(
                    current.name, { draft = current.copy(name = it) },
                    Modifier.fillMaxWidth(), placeholder = "Smart playlist name",
                )

                SectionTitle("Match", Modifier.padding(top = Space.Compact))
                Row(horizontalArrangement = Arrangement.spacedBy(Space.S), verticalAlignment = Alignment.CenterVertically) {
                    AppChip("All", current.matchAll, { draft = current.copy(matchAll = true) })
                    AppChip("Any", !current.matchAll, { draft = current.copy(matchAll = false) })
                    Text(
                        "of the rules below",
                        color = AppColors.TextDim,
                        style = AppType.Status,
                        modifier = Modifier.padding(start = Space.Xs),
                    )
                }

                SectionTitle("Rules", Modifier.padding(top = Space.Compact))
                if (current.rules.isEmpty()) {
                    Text(
                        "No rules yet — every track in your library matches.",
                        color = AppColors.TextDim,
                        style = AppType.Body,
                    )
                }
                current.rules.forEachIndexed { index, rule ->
                    RuleCard(
                        rule = rule,
                        fields = fields,
                        onChange = { updated ->
                            draft = current.copy(rules = current.rules.mapIndexed { i, r -> if (i == index) updated else r })
                        },
                        onRemove = { draft = current.copy(rules = current.rules.filterIndexed { i, _ -> i != index }) },
                    )
                }
                AppButton(
                    "Add rule",
                    onClick = {
                        val field = fields.first()
                        val newRule = SmartRuleInfo(field.key, field.ops.firstOrNull()?.key.orEmpty(), "")
                        draft = current.copy(rules = current.rules + newRule)
                    },
                    icon = AppIcons.Add,
                    enabled = fields.isNotEmpty(),
                )

                SectionTitle("Sort", Modifier.padding(top = Space.Compact))
                AppDropdown(
                    options = sortOptions,
                    selectedKey = current.sort,
                    onSelect = { draft = current.copy(sort = it) },
                    modifier = Modifier.fillMaxWidth(),
                )

                SectionTitle("Limit", Modifier.padding(top = Space.Compact))
                AppTextField(
                    value = if (current.limit == 0u) "" else current.limit.toString(),
                    onValueChange = { text ->
                        val digits = text.filter { it.isDigit() }.take(6)
                        draft = current.copy(limit = digits.toUIntOrNull() ?: 0u)
                    },
                    modifier = Modifier.fillMaxWidth(),
                    placeholder = "0 = no limit",
                    keyboardType = KeyboardType.Number,
                )

                PreviewBlock(preview, previewFailed)

                Column(
                    Modifier.fillMaxWidth().padding(top = Space.S, bottom = Space.Xl),
                    verticalArrangement = Arrangement.spacedBy(Space.S),
                ) {
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(Dimens.RowPadV),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        AppButton("Cancel", onClick = { env.nav.pop() }, modifier = Modifier.weight(1f))
                        AppButton(
                            "Save",
                            onClick = {
                                saving = true
                                env.collections.saveSmart(current.copy(name = current.name.trim())) { env.nav.pop() }
                            },
                            modifier = Modifier.weight(1f),
                            primary = true,
                            enabled = current.name.isNotBlank() && !saving,
                        )
                    }
                    if (id != 0L) {
                        AppButton(
                            "Delete smart playlist",
                            onClick = { confirmDelete = true },
                            modifier = Modifier.fillMaxWidth(),
                            danger = true,
                        )
                    }
                }
            }
        }
    }

    if (confirmDelete) {
        ConfirmDialog(
            message = "Delete this smart playlist? This cannot be undone.",
            confirmLabel = "Delete",
            onConfirm = {
                confirmDelete = false
                // The playlist screen underneath would show "not found": go back to the tab root.
                env.collections.deleteSmart(id) { env.nav.popToRoot() }
            },
            onDismiss = { confirmDelete = false },
        )
    }
}

/** One rule: field and operator dropdowns, a value field when the operator needs one, and a remove button. */
@Composable
private fun RuleCard(
    rule: SmartRuleInfo,
    fields: List<SmartFieldInfo>,
    onChange: (SmartRuleInfo) -> Unit,
    onRemove: () -> Unit,
) {
    val fieldOptions = remember(fields) { fields.map { it.key to it.label } }
    val fieldsByKey = remember(fields) { fields.associateBy { it.key } }
    val field = fieldsByKey[rule.field]
    val opOptions = remember(field) { field?.ops.orEmpty().map { it.key to it.label } }
    val opsByKey = remember(field) { field?.ops.orEmpty().associateBy { it.key } }
    val op = opsByKey[rule.op]
    val cardShape = AppRadii.card
    Column(
        Modifier
            .fillMaxWidth()
            .clip(cardShape)
            .background(AppColors.Surface, cardShape)
            .border(BorderStroke(Dimens.Stroke, AppColors.Line), cardShape)
            .padding(Space.M),
        verticalArrangement = Arrangement.spacedBy(Space.S),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(Space.S), verticalAlignment = Alignment.CenterVertically) {
            AppDropdown(
                options = fieldOptions,
                selectedKey = rule.field,
                onSelect = { key ->
                    if (key != rule.field) {
                        val next = fieldsByKey[key]
                        onChange(SmartRuleInfo(key, next?.ops?.firstOrNull()?.key.orEmpty(), ""))
                    }
                },
                modifier = Modifier.weight(1f),
            )
            Box(Modifier.size(Dimens.Touch).clip(AppRadii.icon).clickable(onClick = onRemove), contentAlignment = Alignment.Center) {
                Icon(AppIcons.Close, "Remove rule", tint = AppColors.TextDim, modifier = Modifier.size(Dimens.IconMd))
            }
        }
        AppDropdown(
            options = opOptions,
            selectedKey = rule.op,
            onSelect = { onChange(rule.copy(op = it)) },
            modifier = Modifier.fillMaxWidth(),
        )
        if (op == null || op.needsValue) {
            AppTextField(
                value = rule.value,
                onValueChange = { onChange(rule.copy(value = it)) },
                modifier = Modifier.fillMaxWidth(),
                placeholder = field?.hint.orEmpty(),
                keyboardType = if (rule.field in NumericFields) KeyboardType.Number else KeyboardType.Text,
            )
        }
    }
}

/** `N tracks match` plus the first few matches inside a rounded card. */
@Composable
private fun PreviewBlock(preview: SmartPreview?, failed: Boolean) {
    val cardShape = AppRadii.card
    Column(Modifier.fillMaxWidth().padding(top = Space.Compact), verticalArrangement = Arrangement.spacedBy(Space.S)) {
        SectionTitle("Preview")
        Column(
            Modifier
                .fillMaxWidth()
                .clip(cardShape)
                .background(AppColors.Surface, cardShape)
                .border(BorderStroke(Dimens.Stroke, AppColors.LineSoft), cardShape)
                .padding(Space.M),
            verticalArrangement = Arrangement.spacedBy(Space.S),
        ) {
            when {
                preview == null -> Text(
                    if (failed) "Check the rules · No preview" else "Loading…",
                    color = AppColors.TextDim, style = AppType.Body,
                )
                else -> {
                    val count = preview.count.toInt()
                    Text(
                        if (failed) "Check the rules · Showing last result" else "${pluralCount(count, "track", "tracks")} match",
                        color = if (failed) AppColors.TextDim else AppColors.Primary,
                        style = AppType.CountBold,
                    )
                    if (preview.tracks.isNotEmpty()) AppDivider()
                    preview.tracks.take(PreviewRows).forEach { track ->
                        Row(
                            Modifier.fillMaxWidth().padding(vertical = Space.Hair),
                            horizontalArrangement = Arrangement.spacedBy(Space.S),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(Modifier.weight(1f)) {
                                Text(
                                    track.title,
                                    color = AppColors.Text, style = AppType.PreviewTitle,
                                    maxLines = 1, overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    track.artist,
                                    color = AppColors.TextDim, style = AppType.PreviewMeta,
                                    maxLines = 1, overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Text(formatDuration(track.durationSecs), color = AppColors.TextDim, style = AppType.Status)
                        }
                    }
                    if (count > PreviewRows) {
                        Text("+ ${count - PreviewRows} more", color = AppColors.TextMute, style = AppType.Body)
                    }
                }
            }
        }
    }
}
