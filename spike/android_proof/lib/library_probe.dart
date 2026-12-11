// P1 memory probe: an album grid shaped like the Compose 1.0.1 Library screen (2 columns, cover card with
// title, artist and year/tracks, mini player, navigation bar), so idle PSS can be compared on the same phone.
// Data is pushed by hand to the app's external files dir (see README); nothing is read from the real app.
import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import 'src/rust/api/proof.dart';

const probeDir =
    '/storage/emulated/0/Android/data/dev.okarin.android_proof/files/lib';

class ProbeAlbum {
  const ProbeAlbum(this.name, this.artist, this.year, this.tracks, this.cover);

  final String name;
  final String artist;
  final int year;
  final int tracks;
  final String cover;
}

/// Returns null when no probe library was pushed.
List<ProbeAlbum>? loadProbeAlbums() {
  final f = File('$probeDir/albums.json');
  if (!f.existsSync()) return null;
  final list = jsonDecode(f.readAsStringSync()) as List<dynamic>;
  return [
    for (final a in list.cast<Map<String, dynamic>>())
      ProbeAlbum(
        a['name'] as String,
        a['artist'] as String,
        a['year'] as int,
        a['tracks'] as int,
        a['cover'] as String,
      ),
  ];
}

class LibraryProbe extends StatelessWidget {
  const LibraryProbe({
    super.key,
    required this.albums,
    required this.state,
    required this.onOpenProof,
  });

  final List<ProbeAlbum> albums;
  final ProofState state;
  final VoidCallback onOpenProof;

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    final tracks = albums.fold<int>(0, (n, a) => n + a.tracks);
    return Scaffold(
      appBar: AppBar(
        title: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text('Azurose'),
            Text(
              '${albums.length} albums · $tracks tracks',
              style: text.bodyMedium,
            ),
          ],
        ),
        actions: [
          IconButton(onPressed: onOpenProof, icon: const Icon(Icons.science)),
        ],
      ),
      body: LayoutBuilder(
        builder: (context, box) {
          const pad = 16.0;
          const gap = 12.0;
          final cell = (box.maxWidth - 2 * pad - gap) / 2;
          final cacheWidth = (cell * MediaQuery.devicePixelRatioOf(context))
              .round();
          return GridView.builder(
            padding: const EdgeInsets.all(pad),
            gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
              crossAxisCount: 2,
              mainAxisSpacing: gap,
              crossAxisSpacing: gap,
              mainAxisExtent: cell + 112,
            ),
            itemCount: albums.length,
            itemBuilder: (context, i) =>
                _AlbumCard(album: albums[i], cacheWidth: cacheWidth),
          );
        },
      ),
      bottomNavigationBar: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          ListTile(
            title: Text(state.title),
            subtitle: Text(state.playing ? 'Playing' : 'Paused'),
            trailing: IconButton.filled(
              onPressed: () => proofCommand(action: 'toggle'),
              icon: Icon(state.playing ? Icons.pause : Icons.play_arrow),
            ),
          ),
          NavigationBar(
            selectedIndex: 0,
            destinations: const [
              NavigationDestination(icon: Icon(Icons.album), label: 'Library'),
              NavigationDestination(
                icon: Icon(Icons.queue_music),
                label: 'Playlists',
              ),
              NavigationDestination(icon: Icon(Icons.search), label: 'Search'),
              NavigationDestination(
                icon: Icon(Icons.bar_chart),
                label: 'Stats',
              ),
              NavigationDestination(icon: Icon(Icons.tune), label: 'Settings'),
            ],
          ),
        ],
      ),
    );
  }
}

class _AlbumCard extends StatelessWidget {
  const _AlbumCard({required this.album, required this.cacheWidth});

  final ProbeAlbum album;
  final int cacheWidth;

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    return Card.filled(
      clipBehavior: Clip.antiAlias,
      margin: EdgeInsets.zero,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          AspectRatio(
            aspectRatio: 1,
            child: Image.file(
              File('$probeDir/covers/${album.cover}'),
              cacheWidth: cacheWidth,
              fit: BoxFit.cover,
              errorBuilder: (_, _, _) =>
                  const ColoredBox(color: Colors.black12),
            ),
          ),
          Padding(
            padding: const EdgeInsets.all(12),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  album.name,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: text.titleMedium,
                ),
                Text(
                  album.artist,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
                Text(
                  '${album.year} · ${album.tracks} tracks',
                  style: text.bodySmall,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
