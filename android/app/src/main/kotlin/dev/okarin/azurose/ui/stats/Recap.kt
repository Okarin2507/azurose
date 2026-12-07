package dev.okarin.azurose.ui.stats

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.okarin.azurose.RecapUi
import dev.okarin.azurose.StatsSection
import dev.okarin.azurose.storage.ListenArtCache
import dev.okarin.azurose.ui.LocalEnv
import dev.okarin.azurose.ui.components.AppButton
import dev.okarin.azurose.ui.components.ArtistAvatar
import dev.okarin.azurose.ui.components.Cover
import dev.okarin.azurose.ui.components.IconTap
import dev.okarin.azurose.ui.icons.AppIcons
import dev.okarin.azurose.ui.nav.Tab
import dev.okarin.azurose.ui.theme.Alpha
import dev.okarin.azurose.ui.theme.AppColors
import dev.okarin.azurose.ui.theme.AppRadii
import dev.okarin.azurose.ui.theme.AppType
import dev.okarin.azurose.ui.theme.Dimens
import dev.okarin.azurose.ui.theme.LocalMotionEnabled
import dev.okarin.azurose.ui.theme.Motion
import dev.okarin.azurose.ui.theme.Space
import dev.okarin.azurose.ui.theme.withAlpha
import uniffi.azurose_ffi.RecapPeriodDto
import uniffi.azurose_ffi.RecapSummaryDto

/**
 * The recap on top of the app: the card of a finished month or the story of a year. Closing it
 * marks it seen, so a finished period is offered only once.
 */
@Composable
fun RecapOverlay() {
    val env = LocalEnv.current
    val vm = env.stats
    val recap by vm.recap.collectAsStateWithLifecycle()
    val r = recap ?: return
    val art by vm.artPaths.collectAsStateWithLifecycle()
    val pictures by env.library.artistPictures.collectAsStateWithLifecycle()
    val settings by env.library.settings.collectAsStateWithLifecycle()
    val s = r.summary
    LaunchedEffect(s) {
        if (s == null) return@LaunchedEffect
        val wanted = ArrayList<ListenArtCache.Request>()
        (s.topTracks.take(5) + listOfNotNull(s.firstListen) + s.monthlyTop.map { it.track })
            .filter { it.cover == null }
            .mapTo(wanted) { ListenArtCache.Request(it.artist, it.album, it.title) }
        s.topAlbums.take(5).filter { it.cover == null }.mapTo(wanted) { ListenArtCache.Request(it.artist, it.title, "") }
        vm.requestArt(wanted, settings)
        s.topArtists.take(5).forEach { env.library.ensureArtistPicture(it.pictureKey, it.name) }
    }
    val viewInStats = {
        vm.setPeriod(r.period)
        vm.setSection(StatsSection.Overview)
        env.nav.playerOpen = false
        env.nav.selectTab(Tab.Stats)
        vm.closeRecap()
    }
    val pics = RecapPics(art, pictures)
    if (r.isStory) {
        RecapStory(r, pics, onClose = vm::closeRecap, onViewInStats = viewInStats)
    } else {
        RecapCard(r, pics, onClose = vm::closeRecap, onViewInStats = viewInStats)
    }
}

/** Snapshot of the cover / portrait caches for the recap. */
private class RecapPics(val art: Map<String, String>, val pictures: Map<String, String>)

// ---- monthly card ---------------------------------------------------------------------------

@Composable
private fun RecapCard(r: RecapUi, pics: RecapPics, onClose: () -> Unit, onViewInStats: () -> Unit) {
    Dialog(onDismissRequest = onClose) {
        val shape = AppRadii.dialog
        Column(
            Modifier
                .fillMaxWidth()
                .clip(shape)
                .background(AppColors.Raised, shape)
                .verticalScroll(rememberScrollState())
                .padding(Space.Xxl),
            verticalArrangement = Arrangement.spacedBy(Space.L),
        ) {
            Text(
                StatsFormat.recapTitle(r.period),
                Modifier.semantics { heading() },
                color = AppColors.Text,
                style = AppType.DialogTitle,
            )
            val s = r.summary
            if (s == null) {
                Box(Modifier.fillMaxWidth().height(120.dp), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(color = AppColors.Primary)
                }
            } else if (s.listens == 0u) {
                Text("No listens this month.", color = AppColors.TextDim, style = AppType.Body)
            } else {
                CardBody(s, pics)
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(Space.S, Alignment.End)) {
                AppButton("Close", onClose)
                AppButton("View in stats", onViewInStats, primary = true)
            }
        }
    }
}

@Composable
private fun CardBody(s: RecapSummaryDto, pics: RecapPics) {
    Column(Modifier.semantics(mergeDescendants = true) {}) {
        Text(
            StatsFormat.duration(s.totalMs),
            color = AppColors.Primary,
            style = AppType.HeroTitle.copy(fontSize = 34.sp, lineHeight = 40.sp, fontFeatureSettings = "tnum"),
        )
        Text(
            "${StatsFormat.plays(s.listens)} · ${s.distinctTracks} tracks · ${s.distinctArtists} artists",
            color = AppColors.TextDim,
            style = AppType.RowMeta,
        )
        StatsFormat.delta(s.totalMs, s.prevTotalMs)?.let { (up, pct) ->
            Text(
                "$pct vs ${StatsFormat.previousLabel(s.period)}",
                color = if (up) AppColors.Positive else AppColors.Warm,
                style = AppType.Status,
            )
        }
    }
    s.topArtists.firstOrNull()?.let { a ->
        CardLine("Top artist", a.name, StatsFormat.playsLine(a.plays, a.ms)) {
            ArtistAvatar(pics.pictures[a.pictureKey], Dimens.SheetCover)
        }
    }
    s.topTracks.firstOrNull()?.let { t ->
        CardLine("Top track", t.title, t.artist) {
            Cover(listenCover(t.cover, pics.art, t.artist, t.album, t.title), size = Dimens.SheetCover)
        }
    }
    s.topAlbums.firstOrNull()?.let { a ->
        CardLine("Top album", a.title, a.artist) {
            Cover(listenCover(a.cover, pics.art, a.artist, a.title, ""), size = Dimens.SheetCover)
        }
    }
    val (name, blurb) = StatsFormat.persona(s.persona)
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.M)) {
        Text(
            name,
            Modifier
                .clip(AppRadii.tag)
                .background(AppColors.ActiveContainer, AppRadii.tag)
                .padding(horizontal = Space.M, vertical = Space.Xs),
            color = AppColors.OnActiveContainer,
            style = AppType.RowTitle,
        )
        Text(blurb, Modifier.weight(1f), color = AppColors.TextDim, style = AppType.RowMeta)
    }
}

@Composable
private fun CardLine(kicker: String, title: String, meta: String, lead: @Composable () -> Unit) {
    Row(
        Modifier.semantics(mergeDescendants = true) {},
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.M),
    ) {
        lead()
        Column(Modifier.weight(1f)) {
            Text(kicker, color = AppColors.Primary, style = AppType.Label)
            Text(title, color = AppColors.Text, style = AppType.RowTitle, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(meta, color = AppColors.TextDim, style = AppType.RowMeta, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

// ---- yearly story ---------------------------------------------------------------------------

private enum class Slide { Intro, Empty, Minutes, First, Artist, Tracks, Albums, Months, Clock, Habits, Summary }

/** The slides worth showing for [s], in order (those without data are skipped), as on desktop. */
private fun slidesOf(s: RecapSummaryDto): List<Slide> {
    if (s.listens == 0u) return listOf(Slide.Empty)
    val v = mutableListOf(Slide.Intro, Slide.Minutes)
    if (s.firstListen != null) v += Slide.First
    if (s.topArtists.isNotEmpty()) v += Slide.Artist
    if (s.topTracks.isNotEmpty()) v += Slide.Tracks
    if (s.topAlbums.isNotEmpty()) v += Slide.Albums
    if (s.buckets.size >= 2 && s.buckets.any { it.ms > 0uL }) v += Slide.Months
    if (s.hours.any { it > 0uL }) v += Slide.Clock
    if (habitTiles(s).isNotEmpty()) v += Slide.Habits
    v += Slide.Summary
    return v
}

private fun habitTiles(s: RecapSummaryDto): List<Pair<String, String>> = buildList {
    s.busiestDay?.takeIf { it.ms > 0uL }?.let {
        add(StatsFormat.date(it.startMs, withYear = false) to "busiest day · ${StatsFormat.thousands(StatsFormat.minutes(it.ms))} min")
    }
    if (s.longestStreakDays > 0u) add("${s.longestStreakDays} days" to "longest streak in a row")
    if (s.activeDays > 0u) add(StatsFormat.thousands(s.activeDays) to "days with music")
    if (s.newArtists > 0u) add(StatsFormat.thousands(s.newArtists) to "new artists discovered")
}

@Composable
private fun RecapStory(r: RecapUi, pics: RecapPics, onClose: () -> Unit, onViewInStats: () -> Unit) {
    Dialog(
        onDismissRequest = onClose,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        val s = r.summary
        val year = (r.period as? RecapPeriodDto.Year)?.year ?: 0
        val slides = remember(s) { s?.let(::slidesOf).orEmpty() }
        var index by rememberSaveable(r.period.toString()) { mutableIntStateOf(0) }
        val i = index.coerceIn(0, (slides.size - 1).coerceAtLeast(0))
        // Read the state when called: the tap detector below keeps the lambdas of its first frame.
        val last = slides.lastIndex
        val next = { if (index < last) index = (index + 1).coerceAtLeast(0) }
        val prev = { if (index > 0) index = (index - 1).coerceAtMost(last.coerceAtLeast(0)) }
        val motion = LocalMotionEnabled.current
        Box(
            Modifier
                .fillMaxSize()
                .background(AppColors.Background)
                .background(Brush.verticalGradient(listOf(AppColors.Primary.withAlpha(Alpha.ArtGlow), AppColors.Background)))
                .windowInsetsPadding(WindowInsets.safeDrawing),
        ) {
            Column(Modifier.fillMaxSize()) {
                // Progress segments and close.
                Row(
                    Modifier.fillMaxWidth().padding(start = Space.Gutter, end = Space.Xs, top = Space.S),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Space.Xs),
                ) {
                    slides.indices.forEach { k ->
                        Box(
                            Modifier
                                .weight(1f)
                                .height(3.dp)
                                .clip(AppRadii.control)
                                .background(if (k <= i) AppColors.Primary else AppColors.Text.withAlpha(Alpha.Tint)),
                        )
                    }
                    if (slides.isEmpty()) Box(Modifier.weight(1f))
                    IconTap(AppIcons.Close, "Close recap", AppColors.Text, onClick = onClose)
                }
                Box(
                    Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .pointerInput(slides.size) {
                            detectTapGestures { pos -> if (pos.x < size.width / 3f) prev() else next() }
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    if (s == null) {
                        CircularProgressIndicator(color = AppColors.Primary)
                    } else {
                        AnimatedContent(
                            targetState = i,
                            transitionSpec = {
                                if (!motion) {
                                    fadeIn(tween(0)) togetherWith fadeOut(tween(0))
                                } else {
                                    val dir = if (targetState > initialState) 1 else -1
                                    (slideInHorizontally(tween(Motion.ScreenMs)) { it / 6 * dir } + fadeIn(tween(Motion.ScreenMs))) togetherWith
                                        (slideOutHorizontally(tween(Motion.ScreenMs)) { -it / 6 * dir } + fadeOut(tween(Motion.ScreenMs / 2)))
                                }
                            },
                            label = "recap-slide",
                        ) { k ->
                            Column(
                                Modifier
                                    .fillMaxSize()
                                    .verticalScroll(rememberScrollState())
                                    .padding(horizontal = Space.Xxl, vertical = Space.L)
                                    .semantics { liveRegion = LiveRegionMode.Polite },
                                verticalArrangement = Arrangement.spacedBy(Space.L, Alignment.CenterVertically),
                            ) {
                                SlideBody(slides.getOrElse(k) { Slide.Empty }, s, year, pics, onClose, onViewInStats)
                            }
                        }
                    }
                }
                // Explicit buttons for TalkBack / Switch Access; taps on the slide do the same.
                Row(
                    Modifier.fillMaxWidth().padding(horizontal = Space.S, vertical = Space.S),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconTap(AppIcons.ChevronLeft, "Previous slide", if (i > 0) AppColors.Text else AppColors.TextMute, enabled = i > 0, onClick = prev)
                    Text(
                        if (slides.isEmpty()) "" else "${i + 1} / ${slides.size}",
                        Modifier.weight(1f),
                        color = AppColors.TextDim,
                        style = AppType.Counter,
                        textAlign = TextAlign.Center,
                    )
                    IconTap(
                        AppIcons.ChevronRight,
                        "Next slide",
                        if (i < slides.lastIndex) AppColors.Text else AppColors.TextMute,
                        enabled = i < slides.lastIndex,
                        onClick = next,
                    )
                }
            }
        }
    }
}

@Composable
private fun Kicker(text: String) {
    Text(text.uppercase(), Modifier.semantics { heading() }, color = AppColors.Primary, style = AppType.HeroMeta)
}

@Composable
private fun Big(text: String, size: Int = 40) {
    Text(
        text,
        color = AppColors.Text,
        style = AppType.HeroTitle.copy(fontSize = size.sp, lineHeight = (size + 6).sp, fontFeatureSettings = "tnum"),
    )
}

@Composable
private fun Line(text: String, dim: Boolean = true) {
    Text(text, color = if (dim) AppColors.TextDim else AppColors.Text, style = AppType.Body.copy(fontSize = 15.sp, lineHeight = 21.sp))
}

@Composable
private fun ColumnScope.SlideBody(
    slide: Slide,
    s: RecapSummaryDto,
    year: Int,
    pics: RecapPics,
    onClose: () -> Unit,
    onViewInStats: () -> Unit,
) {
    when (slide) {
        Slide.Empty -> {
            Big("$year", 72)
            Line("There is almost no listening to recap yet.")
            AppButton("Close", onClose, primary = true)
        }
        Slide.Intro -> {
            Kicker("Your $year recap")
            Big("$year", 72)
            Line("${StatsFormat.thousands(s.listens)} plays across ${StatsFormat.thousands(s.distinctArtists)} artists. Here is how your year sounded.")
            Text("Tap to begin", color = AppColors.TextMute, style = AppType.Status)
        }
        Slide.Minutes -> {
            Kicker("Total listening")
            val min = StatsFormat.minutes(s.totalMs)
            Big(StatsFormat.thousands(min), 64)
            Line("minutes", dim = false)
            val days = min / 1440.0
            Line(if (days >= 1.0) "that's %.1f days of music".format(days) else "that's %.1f hours of music".format(days * 24))
            StatsFormat.delta(s.totalMs, s.prevTotalMs)?.let { (up, pct) ->
                Text("$pct vs ${year - 1}", color = if (up) AppColors.Positive else AppColors.Warm, style = AppType.StatusBold)
            }
            Line("${StatsFormat.thousands(s.listens)} plays · ${StatsFormat.thousands(s.distinctTracks)} different tracks")
        }
        Slide.First -> {
            val t = s.firstListen ?: return
            Kicker("First play of the year")
            Line("You started $year with", dim = false)
            Cover(listenCover(t.cover, pics.art, t.artist, t.album, t.title), size = 180.dp)
            Big(t.title, 26)
            Line(t.artist)
            s.firstListenTs?.let { Line(StatsFormat.date(it)) }
        }
        Slide.Artist -> {
            val a = s.topArtists.first()
            Kicker("Top artist")
            Line("Your most played artist", dim = false)
            ArtistAvatar(pics.pictures[a.pictureKey], 180.dp)
            Big(a.name, 30)
            Line("${StatsFormat.plays(a.plays)} · ${StatsFormat.thousands(StatsFormat.minutes(a.ms))} min")
        }
        Slide.Tracks -> {
            val t = s.topTracks.first()
            Kicker("Top tracks")
            Line("Your most played track", dim = false)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Space.L)) {
                Cover(listenCover(t.cover, pics.art, t.artist, t.album, t.title), size = 96.dp)
                Column(Modifier.weight(1f)) {
                    Big(t.title, 24)
                    Line(t.artist)
                    Line(StatsFormat.plays(t.plays))
                }
            }
            s.topTracks.drop(1).take(4).forEachIndexed { k, x ->
                StoryRow(k + 2, x.title, x.artist, StatsFormat.plays(x.plays)) {
                    Cover(listenCover(x.cover, pics.art, x.artist, x.album, x.title), size = Dimens.RowCover)
                }
            }
        }
        Slide.Albums -> {
            Kicker("Top albums")
            s.topAlbums.take(5).forEachIndexed { k, a ->
                StoryRow(k + 1, a.title, a.artist, StatsFormat.plays(a.plays)) {
                    Cover(listenCover(a.cover, pics.art, a.artist, a.title, ""), size = if (k == 0) 72.dp else Dimens.RowCover)
                }
            }
        }
        Slide.Months -> {
            Kicker("Month by month")
            val peak = s.buckets.maxByOrNull { it.ms }
            peak?.let {
                val m = StatsFormat.local(it.startMs).get(java.util.Calendar.MONTH) + 1
                Big("${StatsFormat.monthName(m)} was your biggest month", 26)
                s.monthlyTop.firstOrNull { t -> t.month.toInt() == m }?.let { t ->
                    Line("On repeat: ${t.track.title} · ${t.track.artist}")
                }
            }
            ActivityChart(s.buckets, Grain.Month)
        }
        Slide.Clock -> {
            Kicker("Listening clock")
            val (name, blurb) = StatsFormat.persona(s.persona)
            Line("You are")
            Big(name, 36)
            Line(blurb)
            HoursChart(s.hours)
            s.hours.indices.maxByOrNull { s.hours[it] }?.let { Line("You listen most around %02d:00".format(it), dim = false) }
        }
        Slide.Habits -> {
            Kicker("Habits")
            Big("How you listened", 30)
            habitTiles(s).chunked(2).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(Space.M)) {
                    row.forEach { (v, l) ->
                        Column(
                            Modifier
                                .weight(1f)
                                .clip(AppRadii.card)
                                .background(AppColors.Card.withAlpha(Alpha.ScrimMid), AppRadii.card)
                                .padding(Space.L)
                                .semantics(mergeDescendants = true) {},
                        ) {
                            Text(v, color = AppColors.Primary, style = AppType.HeroTitle.copy(fontFeatureSettings = "tnum"))
                            Text(l, color = AppColors.TextDim, style = AppType.RowMeta)
                        }
                    }
                    if (row.size == 1) Box(Modifier.weight(1f))
                }
            }
        }
        Slide.Summary -> {
            Kicker("$year in review")
            Column(Modifier.semantics(mergeDescendants = true) {}) {
                Text("Minutes listened", color = AppColors.Primary, style = AppType.LabelBold)
                Big(StatsFormat.thousands(StatsFormat.minutes(s.totalMs)), 44)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(Space.L)) {
                SummaryList("Top artists", s.topArtists.take(5).map { it.name }, Modifier.weight(1f))
                SummaryList("Top tracks", s.topTracks.take(5).map { it.title }, Modifier.weight(1f))
            }
            Text(
                StatsFormat.persona(s.persona).first,
                Modifier
                    .clip(AppRadii.tag)
                    .background(AppColors.ActiveContainer, AppRadii.tag)
                    .padding(horizontal = Space.M, vertical = Space.Xs),
                color = AppColors.OnActiveContainer,
                style = AppType.RowTitle,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(Space.S)) {
                AppButton("Close", onClose)
                AppButton("View in stats", onViewInStats, primary = true)
            }
        }
    }
}

@Composable
private fun SummaryList(title: String, names: List<String>, modifier: Modifier) {
    Column(modifier.semantics(mergeDescendants = true) {}, verticalArrangement = Arrangement.spacedBy(Space.Xs)) {
        Text(title, color = AppColors.Primary, style = AppType.LabelBold)
        names.forEachIndexed { k, n ->
            Text("${k + 1}. $n", color = AppColors.Text, style = AppType.RowTitleSoft, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
private fun StoryRow(rank: Int, title: String, meta: String, trailing: String, lead: @Composable () -> Unit) {
    Row(
        Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.M),
    ) {
        Text("$rank", Modifier.widthIn(min = 20.dp), color = AppColors.Primary, style = AppType.NumericBold)
        lead()
        Column(Modifier.weight(1f)) {
            Text(title, color = AppColors.Text, style = AppType.RowTitle, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(meta, color = AppColors.TextDim, style = AppType.RowMeta, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Text(trailing, color = AppColors.TextDim, style = AppType.Numeric)
    }
}

