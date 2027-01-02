// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for Vietnamese (`vi`).
class AppLocalizationsVi extends AppLocalizations {
  AppLocalizationsVi([String locale = 'vi']) : super(locale);

  @override
  String get appTitle => 'Azurose';

  @override
  String get navLibrary => 'Thư viện';

  @override
  String get navPlaylists => 'Danh sách phát';

  @override
  String get navSearch => 'Tìm kiếm';

  @override
  String get navStats => 'Thống kê';

  @override
  String get navYtMusic => 'YT Music';

  @override
  String get navSettings => 'Cài đặt';

  @override
  String get libraryAlbumsTab => 'Album';

  @override
  String get libraryArtistsTab => 'Nghệ sĩ';

  @override
  String get libraryTracksTab => 'Bài hát';

  @override
  String get libraryEmpty => 'Thư viện trống';

  @override
  String get libraryAddMusic => 'Thêm nhạc';

  @override
  String get libraryLoadError => 'Không đọc được thư viện';

  @override
  String get libraryRetry => 'Thử lại';

  @override
  String albumTrackCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bài hát',
      one: '1 bài hát',
      zero: 'Không có bài hát',
    );
    return '$_temp0';
  }

  @override
  String get playerNothingPlaying => 'Không có gì đang phát';

  @override
  String get playerMiniPlayer => 'Trình phát thu nhỏ';

  @override
  String get playerMiniPlayerTooltip => 'Trình phát thu nhỏ (Ctrl+M)';

  @override
  String get playerMiniOpenMain => 'Mở Azurose';

  @override
  String get playerMiniEmptyArtist => 'Azurose Mini';

  @override
  String get playerPlay => 'Phát';

  @override
  String get playerPause => 'Tạm dừng';

  @override
  String get playerPlayTooltip => 'Phát (Space)';

  @override
  String get playerPauseTooltip => 'Tạm dừng (Space)';

  @override
  String get playerPrevious => 'Trước';

  @override
  String get playerPreviousTooltip => 'Trước (Ctrl+←)';

  @override
  String get playerNext => 'Tiếp';

  @override
  String get playerNextTooltip => 'Tiếp (Ctrl+→)';

  @override
  String get playerSeek => 'Tua';

  @override
  String get playerTabPlaying => 'Đang phát';

  @override
  String get playerAudio => 'Âm thanh';

  @override
  String playerArtistAlbum(String artist, String album) {
    return '$artist · $album';
  }

  @override
  String fullPlayerTitle(String album) {
    return 'Đang phát · $album';
  }

  @override
  String get playerCloseFull => 'Đóng trình phát toàn màn hình (Esc)';

  @override
  String get playerNothingPlayingBody =>
      'Hãy phát nội dung từ thư viện, nó sẽ hiện ở đây.';

  @override
  String get playerPlaybackFailed => 'Không phát được tệp này';

  @override
  String get playerSkipTrack => 'Bỏ qua';

  @override
  String playerSpecStream(String codec, String rate, int bitrate) {
    return '$codec · $rate kHz · $bitrate kbps';
  }

  @override
  String playerSpecLocalFull(String codec, String rate, int bits, int bitrate) {
    return '$codec · $rate kHz · $bits-bit · $bitrate kbps';
  }

  @override
  String playerSpecLocalNoBitrate(String codec, String rate, int bits) {
    return '$codec · $rate kHz · $bits-bit';
  }

  @override
  String playerSpecLocalLossy(String codec, String rate, int bitrate) {
    return '$codec · $rate kHz · $bitrate kbps';
  }

  @override
  String playerSpecLocalRateOnly(String codec, String rate) {
    return '$codec · $rate kHz';
  }

  @override
  String get playerCoverSwipeHint =>
      'Vuốt ngang để đổi bài, vuốt xuống để đóng';

  @override
  String get placeholderTitle => 'Sắp ra mắt';

  @override
  String get placeholderBody =>
      'Màn hình này sẽ có trong các gói công việc P5.';

  @override
  String backTo(String parent) {
    return 'Quay lại $parent';
  }

  @override
  String get searchHint => 'Tìm trong thư viện';

  @override
  String get searchFilterAll => 'Tất cả';

  @override
  String get searchCompactHint => 'Tìm bài hát, album, nghệ sĩ';

  @override
  String searchGroupHeading(String name, int count) {
    return '$name ($count)';
  }

  @override
  String searchShowAll(int count) {
    return 'Hiện tất cả $count';
  }

  @override
  String searchNothingMatches(String query) {
    return 'Không có kết quả cho “$query”';
  }

  @override
  String get searchTryFewerWords => 'Thử ít từ hơn';

  @override
  String get searchFailed => 'Tìm kiếm thất bại';

  @override
  String searchTruncated(int count) {
    return 'Đang hiện $count kết quả đầu. Hãy thu hẹp tìm kiếm.';
  }

  @override
  String get searchRecentTitle => 'Tìm kiếm gần đây';

  @override
  String get searchClearRecents => 'Xóa lịch sử tìm kiếm';

  @override
  String get searchRemoveRecent => 'Xóa mục tìm kiếm gần đây';

  @override
  String searchKeyboardHint(String play, String queue, String down) {
    return '$play để phát kết quả đầu · $queue để thêm vào hàng đợi · $down để vào kết quả';
  }

  @override
  String get playerShuffle => 'Phát ngẫu nhiên';

  @override
  String get playerRepeat => 'Lặp lại';

  @override
  String get playerVolume => 'Âm lượng';

  @override
  String get playerMute => 'Tắt tiếng';

  @override
  String get playerFull => 'Trình phát toàn màn hình';

  @override
  String get paneUpNext => 'Tiếp theo';

  @override
  String get paneLyrics => 'Lời bài hát';

  @override
  String get dialogCancel => 'Hủy';

  @override
  String get queueNowPlaying => 'Đang phát';

  @override
  String queuePlayNextHeading(int count) {
    return 'Phát tiếp theo · $count';
  }

  @override
  String queueNextFromHeading(String source, int cursor, int total) {
    return 'Tiếp theo từ $source · $cursor trên $total';
  }

  @override
  String get queueNextUpHeading => 'Sắp phát';

  @override
  String get queueClearShort => 'Xóa';

  @override
  String get queueClearPlayNext => 'Xóa phần phát tiếp theo';

  @override
  String get queueGoToCurrent => 'Đến bài đang phát';

  @override
  String get actionSaveQueueAsPlaylist => 'Lưu hàng đợi thành danh sách phát…';

  @override
  String get queueSaveAsPlaylist => 'Lưu thành danh sách phát';

  @override
  String get queueSaveDialogTitle => 'Lưu hàng đợi thành danh sách phát';

  @override
  String get queueSaveAction => 'Lưu';

  @override
  String get queuePlaylistNameLabel => 'Tên danh sách phát';

  @override
  String get queueEmptyTitle => 'Hàng đợi trống';

  @override
  String get queueEndOfQueue => 'Hết hàng phát';

  @override
  String get queueEmptyAction => 'Phát nội dung từ thư viện';

  @override
  String get queueLoadError => 'Không tải được hàng đợi';

  @override
  String queueSaveDefaultName(String date) {
    return 'Hàng đợi · $date';
  }

  @override
  String queueFooterTracks(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bài hát',
      one: '1 bài hát',
    );
    return '$_temp0';
  }

  @override
  String queueFooterSummary(int count, String duration) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bài hát',
      one: '1 bài hát',
    );
    return '$_temp0 · $duration';
  }

  @override
  String get lyricsLoadError => 'Không đọc được tệp lời bài hát';

  @override
  String get queueShowMore => 'Hiện thêm';

  @override
  String queueSelectedCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Đã chọn $count',
      one: 'Đã chọn 1',
    );
    return '$_temp0';
  }

  @override
  String get queueRemoveSelected => 'Xóa';

  @override
  String get queueClearSelection => 'Bỏ chọn';

  @override
  String get queueDragHandle => 'Kéo để sắp xếp lại';

  @override
  String get queueOpenMenu => 'Tùy chọn hàng đợi';

  @override
  String get lyricsLoading => 'Đang tải lời bài hát';

  @override
  String get lyricsNoneTitle => 'Không có lời bài hát cho bài này';

  @override
  String get lyricsSearchOnline => 'Tìm trên mạng';

  @override
  String get lyricsReload => 'Tải lại';

  @override
  String get lyricsSynced => 'Đồng bộ';

  @override
  String get lyricsNotSynced => 'Không đồng bộ';

  @override
  String lyricsSourceLine(String source, String state) {
    return 'Nguồn: $source · $state';
  }

  @override
  String get lyricsSearchNone => 'Không tìm thấy lời bài hát trên mạng';

  @override
  String get lyricsSearchUnreachable =>
      'Không kết nối được tới các nguồn lời bài hát';

  @override
  String get shortcutsSheet => 'Phím tắt';

  @override
  String get startupFailed => 'Azurose không thể khởi động';

  @override
  String get startupFailedHint =>
      'Hãy khởi động lại ứng dụng. Chi tiết nằm trong native-error.log ở thư mục dữ liệu ứng dụng.';

  @override
  String get albumEmpty => 'Album này không có bài hát';

  @override
  String get engineDisconnected => 'Mất kết nối tới engine phát nhạc';

  @override
  String get engineDisconnectedHint =>
      'Hãy thử lại. Nếu vẫn tiếp diễn, hãy khởi động lại Azurose; chi tiết nằm trong native-error.log.';

  @override
  String albumCardSubtitle(String artist, int year) {
    return '$artist · $year';
  }

  @override
  String get trackPlaying => 'Đang phát';

  @override
  String get actionMoreOptions => 'Tùy chọn khác';

  @override
  String get actionPlayNext => 'Phát tiếp theo';

  @override
  String get actionAddToQueue => 'Thêm vào hàng đợi';

  @override
  String get actionAddToFavorites => 'Thêm vào yêu thích';

  @override
  String get actionRemoveFromFavorites => 'Bỏ khỏi yêu thích';

  @override
  String get actionAddToPlaylist => 'Thêm vào danh sách phát…';

  @override
  String get actionRemoveFromPlaylist => 'Bỏ khỏi danh sách phát này';

  @override
  String get actionRemoveFromQueue => 'Bỏ khỏi hàng đợi';

  @override
  String get actionMoveUp => 'Di chuyển lên';

  @override
  String get actionMoveDown => 'Di chuyển xuống';

  @override
  String get actionPlayNow => 'Phát ngay';

  @override
  String get actionGoToAlbum => 'Đến album';

  @override
  String get actionGoToArtist => 'Đến nghệ sĩ';

  @override
  String get actionEditTags => 'Sửa thẻ…';

  @override
  String get actionEditAlbumTags => 'Sửa thẻ album…';

  @override
  String get actionRemoveFromLibrary => 'Xóa khỏi thư viện…';

  @override
  String get actionOpen => 'Mở';

  @override
  String get actionNewPlaylist => 'Danh sách phát mới…';

  @override
  String get actionNewSmartPlaylist => 'Danh sách phát thông minh mới…';

  @override
  String get actionRename => 'Đổi tên';

  @override
  String get actionChangeCover => 'Đổi ảnh bìa…';

  @override
  String get actionRemoveCover => 'Xóa ảnh bìa';

  @override
  String get actionEditRules => 'Sửa quy tắc…';

  @override
  String get actionExportM3U8 => 'Xuất dạng M3U8';

  @override
  String get actionExportZip => 'Xuất dạng ZIP';

  @override
  String get actionDeletePlaylist => 'Xóa danh sách phát';

  @override
  String get actionChangePicture => 'Đổi ảnh…';

  @override
  String get actionResetPicture => 'Đặt lại ảnh';

  @override
  String get actionClearQueue => 'Xóa hàng đợi';

  @override
  String get snackUndo => 'Hoàn tác';

  @override
  String snackAddedToQueue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Đã thêm $count bài hát vào hàng đợi',
      one: 'Đã thêm vào hàng đợi',
    );
    return '$_temp0';
  }

  @override
  String snackPlaysNext(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bài hát sẽ phát tiếp theo',
      one: 'Sẽ phát tiếp theo',
    );
    return '$_temp0';
  }

  @override
  String snackRemovedFromQueue(String title) {
    return 'Đã bỏ “$title” khỏi hàng đợi';
  }

  @override
  String get snackMovedInQueue => 'Đã di chuyển trong hàng đợi';

  @override
  String get snackClearedQueue => 'Đã xóa hàng đợi';

  @override
  String snackRemovedFromPlaylist(String name) {
    return 'Đã bỏ khỏi “$name”';
  }

  @override
  String snackDeletedPlaylist(String name) {
    return 'Đã xóa “$name”';
  }

  @override
  String snackAddedToPlaylist(String name) {
    return 'Đã thêm vào “$name”';
  }

  @override
  String snackSavedQueue(String name) {
    return 'Đã lưu “$name”';
  }

  @override
  String get windowMinimize => 'Thu nhỏ';

  @override
  String get windowMaximize => 'Phóng to';

  @override
  String get windowRestore => 'Khôi phục';

  @override
  String get windowClose => 'Đóng';

  @override
  String get titleSearchTooltip => 'Tìm kiếm (Ctrl+F)';

  @override
  String get sidebarCollapse => 'Thu gọn thanh bên';

  @override
  String get sidebarExpand => 'Mở rộng thanh bên';

  @override
  String get paneClose => 'Đóng bảng';

  @override
  String get playerQueueTooltip => 'Tiếp theo (Q)';

  @override
  String get playerLyricsTooltip => 'Lời bài hát (L)';

  @override
  String get playerUnmute => 'Bật tiếng';

  @override
  String get outputChipTooltip => 'Đầu ra âm thanh';

  @override
  String outputBitPerfect(int bits, String rate) {
    return 'Bit-perfect · $bits/$rate';
  }

  @override
  String outputDirect(int bits, String rate) {
    return 'Trực tiếp · $bits/$rate';
  }

  @override
  String get outputBitPerfectPlain => 'Bit-perfect';

  @override
  String get outputDirectPlain => 'Trực tiếp';

  @override
  String get outputNotBitPerfect => 'Không phải bit-perfect';

  @override
  String get outputNotBitPerfectHint =>
      'Azurose thay đổi tín hiệu trước khi tới thiết bị.';

  @override
  String get outputShared => 'Đầu ra chia sẻ';

  @override
  String playerArtistBitPerfect(String artist) {
    return '$artist · Bit-perfect';
  }

  @override
  String playerArtistDirect(String artist) {
    return '$artist · Trực tiếp';
  }

  @override
  String get commonCancel => 'Hủy';

  @override
  String get settingsSearchHint => 'Tìm trong cài đặt';

  @override
  String settingsSearchResultPrefix(String group, String title) {
    return '$group · $title';
  }

  @override
  String get settingsClearSearch => 'Xóa tìm kiếm';

  @override
  String settingsSearchNoResults(String query) {
    return 'Không có cài đặt nào khớp “$query”';
  }

  @override
  String get settingsSaveFailed => 'Không lưu được cài đặt.';

  @override
  String get settingsLoadFailed => 'Không đọc được cài đặt';

  @override
  String get settingsLoadFailedHint =>
      'Hãy thử lại. Nếu vẫn tiếp diễn, hãy khởi động lại Azurose.';

  @override
  String get settingsGroupPlayback => 'Phát nhạc';

  @override
  String get settingsGroupPlaybackSummary => 'Crossfade, ReplayGain';

  @override
  String get settingsGroupAudioOutput => 'Đầu ra âm thanh';

  @override
  String get settingsGroupAudioOutputSummary => 'Thiết bị đầu ra, bit-perfect';

  @override
  String get settingsGroupEqualizer => 'Bộ cân bằng';

  @override
  String get settingsGroupEqualizerSummary => 'EQ tham số và cấu hình';

  @override
  String get settingsGroupLibrary => 'Thư viện';

  @override
  String get settingsGroupLibrarySummary => 'Thư mục, quét nhạc';

  @override
  String get settingsGroupAppearance => 'Giao diện';

  @override
  String get settingsGroupAppearanceSummary => 'Chủ đề, màu nhấn, hiệu ứng';

  @override
  String get settingsGroupOnline => 'Nguồn trực tuyến';

  @override
  String get settingsGroupOnlineSummary => 'Ảnh bìa, ảnh nghệ sĩ, lời bài hát';

  @override
  String get settingsGroupIntegrations => 'Tích hợp';

  @override
  String get settingsGroupIntegrationsSummary => 'Khay hệ thống, Discord';

  @override
  String get settingsGroupHistory => 'Lịch sử và tổng kết';

  @override
  String get settingsGroupHistorySummary => 'Lịch sử nghe, tổng kết';

  @override
  String get settingsGroupBackup => 'Sao lưu và khôi phục';

  @override
  String get settingsGroupBackupSummary =>
      'Sao lưu, nhập và xuất danh sách phát';

  @override
  String get settingsGroupAdvanced => 'Nâng cao';

  @override
  String get settingsGroupAdvancedSummary => 'Đồ họa, pin';

  @override
  String get settingsGroupAbout => 'Giới thiệu';

  @override
  String get settingsGroupAboutSummary => 'Phiên bản, giấy phép, phím tắt';

  @override
  String get settingsReplayGain => 'ReplayGain';

  @override
  String get settingsReplayGainDescription =>
      'Cân bằng độ lớn giữa các bài hát.';

  @override
  String get settingsReplayGainOff => 'Tắt';

  @override
  String get settingsReplayGainTrack => 'Bài hát';

  @override
  String get settingsReplayGainAlbum => 'Album';

  @override
  String get settingsCrossfade => 'Crossfade';

  @override
  String get settingsCrossfadeDescription =>
      'Chuyển mờ giữa các bài. Bỏ qua trong cùng một album.';

  @override
  String get settingsCrossfadeDirectHint =>
      'Không khả dụng với đầu ra trực tiếp.';

  @override
  String get settingsCrossfadeOff => 'Tắt';

  @override
  String get settingsPeqLoadFailed => 'Không đọc được bộ cân bằng';

  @override
  String settingsCrossfadeValue(int seconds) {
    return '$seconds giây';
  }

  @override
  String get settingsAutoReplayGain => 'Tự động quét ReplayGain';

  @override
  String get settingsAutoReplayGainDescription =>
      'Ghi thẻ ReplayGain khi bài hát được thêm hoặc cập nhật.';

  @override
  String get settingsScanReplayGainNow => 'Quét ReplayGain ngay';

  @override
  String get settingsScanReplayGainNowDescription =>
      'Đo độ lớn của từng bài và ghi thẻ.';

  @override
  String get settingsOutputDevice => 'Thiết bị đầu ra';

  @override
  String get settingsOutputDeviceDescription => 'Nơi âm thanh được phát.';

  @override
  String get settingsOutputSystemDefault => 'Mặc định hệ thống (chia sẻ)';

  @override
  String get settingsOutputBitPerfectTag => 'Bit-perfect';

  @override
  String get settingsRefreshDevices => 'Làm mới';

  @override
  String get settingsDirectVolumeBridge => 'Phím âm lượng với đầu ra trực tiếp';

  @override
  String get settingsDirectVolumeBridgeDescription =>
      'Phím âm lượng hệ thống điều khiển thiết bị ALSA trực tiếp qua cầu PipeWire.';

  @override
  String get settingsDirectVolumeBridgeVirtualSink => 'Cầu PipeWire';

  @override
  String get settingsDirectVolumeBridgeHardwareOnly => 'Chỉ mixer phần cứng';

  @override
  String get settingsEqualizer => 'Bộ cân bằng';

  @override
  String get settingsEqualizerDescription => 'Điều chỉnh âm thanh theo tần số.';

  @override
  String get settingsPeqProfile => 'Cấu hình';

  @override
  String get settingsPeqSaveAs => 'Lưu thành…';

  @override
  String get settingsPeqProfileName => 'Tên cấu hình';

  @override
  String get settingsPeqImport => 'Nhập…';

  @override
  String get settingsPeqExport => 'Xuất…';

  @override
  String get settingsPeqReset => 'Đặt lại';

  @override
  String get settingsPeqDelete => 'Xóa';

  @override
  String get settingsPeqPreamp => 'Tiền khuếch đại';

  @override
  String get settingsPeqAutoPreamp => 'Tự động đặt tiền khuếch đại';

  @override
  String get settingsPeqAutoPreampDescription =>
      'Đặt tiền khuếch đại theo mức tăng mạnh nhất của dải.';

  @override
  String settingsPeqBand(int number) {
    return 'Dải $number';
  }

  @override
  String get settingsPeqType => 'Loại';

  @override
  String get settingsPeqFrequency => 'Tần số';

  @override
  String get settingsPeqGain => 'Độ tăng';

  @override
  String get settingsPeqQ => 'Q';

  @override
  String get settingsPeqAddBand => 'Thêm dải';

  @override
  String get settingsPeqRemoveBand => 'Xóa dải';

  @override
  String get settingsPeqEnableBand => 'Bật dải';

  @override
  String get settingsPeqFilterPk => 'Đỉnh';

  @override
  String get settingsPeqFilterLsq => 'Nâng dải tần thấp';

  @override
  String get settingsPeqFilterHsq => 'Nâng dải tần cao';

  @override
  String get settingsPeqFilterLp => 'Cắt dải tần thấp';

  @override
  String get settingsPeqFilterHp => 'Cắt dải tần cao';

  @override
  String get settingsPeqGraphLabel => 'Đồ thị đáp ứng bộ cân bằng';

  @override
  String get settingsPeqDirectOutputNotice =>
      'Bộ cân bằng bị bỏ qua do đầu ra bit-perfect';

  @override
  String get settingsPeqDirectOutputHint =>
      'Đầu ra trực tiếp phát tín hiệu nguyên bản nên chỉnh bộ cân bằng không có tác dụng. Cấu hình đã lưu của bạn vẫn được giữ.';

  @override
  String get settingsFilePath => 'Đường dẫn tệp';

  @override
  String get settingsLibraryFolders => 'Thư mục thư viện';

  @override
  String get settingsAndroidMusicAccess => 'Quyền truy cập nhạc';

  @override
  String get settingsAndroidMusicAccessDescription =>
      'Cho phép Azurose đọc âm thanh, ảnh bìa và gửi thông báo phát nhạc.';

  @override
  String get settingsAndroidMusicAccessAction => 'Cho phép truy cập';

  @override
  String get settingsAndroidMusicAccessDenied =>
      'Quyền truy cập nhạc chưa được cấp.';

  @override
  String get settingsAndroidMusicRefreshFailed =>
      'Không làm mới được thư viện nhạc. Hãy thử lại.';

  @override
  String get settingsLibraryFoldersDescription =>
      'Các thư mục Azurose quét để tìm nhạc.';

  @override
  String get settingsIosDocumentsHint =>
      'Thêm nhạc qua ứng dụng Tệp (Trên iPhone của tôi → Azurose), hoặc chọn thư mục bên dưới.';

  @override
  String get settingsIosDocumentsFolder => 'Thư mục Azurose trong ứng dụng Tệp';

  @override
  String get settingsIosChooseFolder => 'Chọn thư mục…';

  @override
  String get settingsIosCopyLog => 'Sao chép nhật ký nhập';

  @override
  String get settingsIosLogCopied => 'Đã sao chép nhật ký nhập.';

  @override
  String get settingsIosLogEmpty => 'Chưa có nhật ký nhập.';

  @override
  String get settingsIosFolderAccessLost =>
      'Đã mất quyền truy cập — chọn lại thư mục này để kết nối lại.';

  @override
  String get settingsIosReconnectFolder => 'Kết nối lại';

  @override
  String get settingsAddFolders => 'Thêm thư mục…';

  @override
  String get settingsAddFiles => 'Thêm tệp…';

  @override
  String get settingsRemoveFolder => 'Xóa thư mục';

  @override
  String get settingsWatchFolders => 'Theo dõi thay đổi thư mục';

  @override
  String get settingsWatchFoldersDescription =>
      'Quét lại khi tệp trong các thư mục này thay đổi.';

  @override
  String get settingsScanOnStartup => 'Quét khi khởi động';

  @override
  String get settingsScanOnStartupDescription =>
      'Quét thư viện mỗi lần Azurose khởi động.';

  @override
  String get settingsRescanLibrary => 'Quét lại thư viện';

  @override
  String get settingsRescanLibraryDescription =>
      'Quét lại mọi thư mục thư viện.';

  @override
  String get settingsCancelScan => 'Hủy quét';

  @override
  String get settingsRemoveMissingTracks => 'Xóa các bài bị thiếu…';

  @override
  String get settingsRemoveMissingTracksHint =>
      'Khả dụng sau khi lần quét phát hiện bài bị thiếu.';

  @override
  String get settingsTheme => 'Chủ đề';

  @override
  String get settingsThemeDescription =>
      'Màu sáng hoặc tối, hoặc theo hệ thống.';

  @override
  String get settingsThemeSystem => 'Hệ thống';

  @override
  String get settingsThemeLight => 'Sáng';

  @override
  String get settingsThemeDark => 'Tối';

  @override
  String get settingsAccentFromCover => 'Dùng màu của ảnh bìa';

  @override
  String get settingsAccentFromCoverDescription =>
      'Nhuộm màu ứng dụng theo ảnh bìa album hiện tại.';

  @override
  String get settingsAccentSource => 'Nguồn màu Material';

  @override
  String get settingsAccentSourceDescription =>
      'Nhuộm màu ứng dụng theo bảng mặc định, ảnh bìa đang phát hoặc hình nền máy.';

  @override
  String get settingsAccentSourceDefault => 'Mặc định';

  @override
  String get settingsAccentSourceCover => 'Ảnh bìa';

  @override
  String get settingsAccentSourceWallpaper => 'Hình nền';

  @override
  String get settingsAppScale => 'Tỷ lệ giao diện';

  @override
  String get settingsAppScaleDescription =>
      'Phóng to hoặc thu nhỏ toàn bộ giao diện cho vừa màn hình mà không vỡ bố cục.';

  @override
  String get settingsAppScaleReset => 'Đặt lại';

  @override
  String get settingsEnableAnimations => 'Hiệu ứng chuyển động';

  @override
  String get settingsEnableAnimationsDescription =>
      'Cũng tuân theo thiết lập giảm chuyển động của hệ thống.';

  @override
  String get settingsShowTitlebar => 'Hiện nút cửa sổ';

  @override
  String get settingsShowTitlebarDescription =>
      'Nút thu nhỏ, phóng to và đóng trên thanh tiêu đề.';

  @override
  String get settingsLanguage => 'Ngôn ngữ';

  @override
  String get settingsLanguageDescription =>
      'Ngôn ngữ của ứng dụng. Hệ thống sẽ theo máy tính của bạn.';

  @override
  String get settingsLanguageSystem => 'Hệ thống';

  @override
  String get settingsLanguageEnglish => 'English';

  @override
  String get settingsLanguageVietnamese => 'Tiếng Việt';

  @override
  String get settingsArtworkProviders => 'Ảnh bìa album';

  @override
  String get settingsArtworkProvidersDescription =>
      'Azurose có thể tải ảnh bìa còn thiếu từ các dịch vụ này.';

  @override
  String get settingsArtworkItunes => 'iTunes';

  @override
  String get settingsArtworkDeezer => 'Deezer';

  @override
  String get settingsArtworkMusicbrainz => 'MusicBrainz';

  @override
  String get settingsArtworkDiscogs => 'Discogs';

  @override
  String get settingsResyncCovers => 'Đồng bộ lại ảnh bìa';

  @override
  String get settingsResyncCoversDescription =>
      'Xóa ảnh bìa đã lưu đệm và trích xuất lại từ các tệp.';

  @override
  String get settingsArtistPictures => 'Ảnh nghệ sĩ';

  @override
  String get settingsArtistPicturesDescription =>
      'Azurose có thể tải ảnh nghệ sĩ từ các dịch vụ này.';

  @override
  String get settingsArtistDeezer => 'Deezer';

  @override
  String get settingsArtistNetease => 'NetEase';

  @override
  String get settingsArtistTheaudiodb => 'TheAudioDB';

  @override
  String get settingsArtistFanart => 'fanart.tv';

  @override
  String get settingsArtistDiscogs => 'Discogs';

  @override
  String get settingsRefreshArtistPictures => 'Làm mới ảnh nghệ sĩ';

  @override
  String get settingsRefreshArtistPicturesDescription =>
      'Bỏ qua ảnh nghệ sĩ đã tải và tìm lại. Ảnh do bạn đặt vẫn được giữ.';

  @override
  String get settingsLyricsProviders => 'Lời bài hát';

  @override
  String get settingsLyricsProvidersDescription =>
      'Azurose có thể tải lời bài hát từ các dịch vụ này.';

  @override
  String get settingsLyricsLrclib => 'LRCLIB';

  @override
  String get settingsLyricsNetease => 'NetEase';

  @override
  String get settingsLyricsKugou => 'Kugou';

  @override
  String get settingsLyricsOvh => 'Lyrics.ovh';

  @override
  String get settingsApiKeys => 'Khóa API';

  @override
  String get settingsApiKeysDescription =>
      'Khóa riêng là tùy chọn khi đã có khóa tích hợp.';

  @override
  String get settingsDiscogsToken => 'Token Discogs';

  @override
  String get settingsTheaudiodbKey => 'Khóa TheAudioDB';

  @override
  String get settingsFanartKey => 'Khóa fanart.tv';

  @override
  String get settingsKeyUsingYours => 'Đang dùng khóa của bạn';

  @override
  String get settingsKeyUsingBuiltin => 'Đang dùng khóa tích hợp';

  @override
  String get settingsKeyNeedsKey => 'Cần khóa';

  @override
  String get settingsEnableTray => 'Hiện biểu tượng khay';

  @override
  String get settingsEnableTrayDescription =>
      'Giữ Azurose trong tầm một cú nhấp ở khay hệ thống.';

  @override
  String get settingsMinimizeToTray => 'Khi đóng cửa sổ';

  @override
  String get settingsMinimizeToTrayDescription =>
      'Điều gì xảy ra khi bạn đóng cửa sổ.';

  @override
  String get settingsCloseAsk => 'Hỏi';

  @override
  String get settingsCloseMinimizeToTray => 'Thu nhỏ vào khay';

  @override
  String get settingsCloseQuit => 'Thoát';

  @override
  String get closePromptTitle => 'Phát trong nền';

  @override
  String get closePromptBody =>
      'Giữ nhạc phát trong nền? Nếu chọn Thu nhỏ, trình phát vẫn hoạt động trong khay hệ thống khi đóng. Bạn có thể đổi cài đặt này bất cứ lúc nào từ menu chuột phải của biểu tượng khay.';

  @override
  String get closePromptRemember => 'Ghi nhớ lựa chọn';

  @override
  String get closePromptMinimize => 'Thu nhỏ';

  @override
  String get closePromptQuit => 'Thoát';

  @override
  String get settingsPickerFailed => 'Không mở được hộp chọn tệp.';

  @override
  String get settingsEnableDiscordRpc => 'Hiện bài đang phát trên Discord';

  @override
  String get settingsEnableDiscordRpcDescription =>
      'Chia sẻ bài hát hiện tại với Discord.';

  @override
  String get settingsDiscordConnected => 'Đã kết nối Discord.';

  @override
  String get settingsDiscordWaiting => 'Đang chờ Discord.';

  @override
  String get settingsDiscordRejected => 'Discord từ chối kết nối.';

  @override
  String get settingsDiscordFetchArtwork => 'Hiện ảnh bìa album trên Discord';

  @override
  String get settingsDiscordFetchArtworkDescription =>
      'Dùng các nguồn ảnh bìa trong Nguồn trực tuyến.';

  @override
  String get settingsListeningStats => 'Giữ lịch sử nghe';

  @override
  String get settingsListeningStatsDescription =>
      'Ghi lại nội dung bạn nghe để làm thống kê và tổng kết.';

  @override
  String get settingsRecapPopups => 'Hiện tổng kết tháng và năm';

  @override
  String get settingsRecapPopupsDescription => 'Hiện tổng kết khi đến kỳ.';

  @override
  String get settingsRecapPopupsDisabledHint => 'Hãy bật lịch sử nghe trước.';

  @override
  String get settingsImportHistory => 'Nhập lịch sử…';

  @override
  String get settingsImportHistoryDescription =>
      'Gộp lịch sử nghe từ tệp JSONL hoặc CSV.';

  @override
  String get settingsExportHistory => 'Xuất lịch sử…';

  @override
  String get settingsExportHistoryDescription => 'Lưu lịch sử nghe ra tệp.';

  @override
  String get settingsClearHistory => 'Xóa lịch sử…';

  @override
  String get settingsClearHistoryDescription => 'Xóa mọi lượt nghe đã ghi.';

  @override
  String get settingsClearHistoryTitle => 'Xóa lịch sử nghe?';

  @override
  String settingsClearHistoryBody(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'Việc này xóa toàn bộ $count lượt nghe đã ghi. Hãy xuất trước nếu bạn muốn giữ bản sao.',
      one: 'Việc này xóa 1 lượt nghe đã ghi. Hãy xuất trước nếu bạn muốn giữ bản sao.',
      zero: 'Việc này xóa mọi lượt nghe đã ghi. Hãy xuất trước nếu bạn muốn giữ bản sao.',
    );
    return '$_temp0';
  }

  @override
  String settingsOutputBitPerfectDevice(String label) {
    return '$label · Bit-perfect';
  }

  @override
  String settingsPeqDecibels(String value) {
    return '$value dB';
  }

  @override
  String settingsPeqHertz(String value) {
    return '$value Hz';
  }

  @override
  String get settingsDeleteHistory => 'Xóa lịch sử';

  @override
  String get settingsHistoryFormat => 'Định dạng';

  @override
  String get settingsHistoryFormatJsonl => 'JSON Lines (.jsonl)';

  @override
  String get settingsHistoryFormatCsv => 'CSV (.csv)';

  @override
  String get settingsExportBackup => 'Xuất bản sao lưu…';

  @override
  String get settingsExportBackupDescription =>
      'Lưu danh sách phát, yêu thích, cài đặt và lịch sử nghe vào một tệp.';

  @override
  String get settingsImportBackup => 'Nhập bản sao lưu hoặc danh sách phát…';

  @override
  String get settingsImportBackupDescription =>
      'Thêm tệp ZIP sao lưu hoặc tệp danh sách phát (M3U8).';

  @override
  String get settingsImportUnsupportedFile => 'Azurose không nhập được tệp đó.';

  @override
  String get settingsGpuPreference => 'Bộ xử lý đồ họa';

  @override
  String get settingsGpuIntegrated => 'GPU tích hợp';

  @override
  String get settingsGpuDiscrete => 'GPU rời';

  @override
  String get settingsAppliesAfterRestart => 'Áp dụng sau khi khởi động lại.';

  @override
  String get settingsDisplayBackend => 'Nền tảng hiển thị';

  @override
  String get settingsDisplayAuto => 'Tự động';

  @override
  String get settingsDisplayWayland => 'Wayland';

  @override
  String get settingsDisplayX11 => 'X11';

  @override
  String settingsAboutVersion(String version) {
    return 'Phiên bản $version';
  }

  @override
  String get settingsAboutLicense => 'Giấy phép';

  @override
  String get settingsAboutLicenseValue => 'EUPL-1.2';

  @override
  String get settingsOpenSourceLicenses => 'Giấy phép mã nguồn mở';

  @override
  String get settingsOpenSourceLicensesDescription =>
      'Giấy phép của phần mềm Azurose sử dụng.';

  @override
  String get settingsProject => 'Dự án';

  @override
  String get settingsProjectUrl => 'github.com/Okarin2507/azurose';

  @override
  String get settingsKeyboardShortcuts => 'Phím tắt';

  @override
  String get settingsKeyboardShortcutsDescription =>
      'Phím để phát, điều hướng và chỉnh sửa.';

  @override
  String get settingsShortcutsGlobal => 'Toàn cục';

  @override
  String get settingsShortcutsPlayback => 'Phát nhạc';

  @override
  String get settingsShortcutsLists => 'Danh sách và tìm kiếm';

  @override
  String get settingsShortcutPlayPause => 'Phát hoặc tạm dừng';

  @override
  String get settingsShortcutPreviousTrack => 'Bài trước';

  @override
  String get settingsShortcutNextTrack => 'Bài tiếp theo';

  @override
  String get settingsShortcutSeekBack => 'Tua lại 10 giây';

  @override
  String get settingsShortcutSeekForward => 'Tua tới 10 giây';

  @override
  String get settingsShortcutVolumeUp => 'Tăng âm lượng';

  @override
  String get settingsShortcutVolumeDown => 'Giảm âm lượng';

  @override
  String get settingsShortcutVolumeUpDown => 'Tăng / giảm âm lượng';

  @override
  String get settingsShortcutFocusRegions => 'Chuyển tiêu điểm giữa các vùng';

  @override
  String get settingsShortcutMute => 'Tắt tiếng';

  @override
  String get settingsShortcutShuffle => 'Phát ngẫu nhiên';

  @override
  String get settingsShortcutRepeat => 'Lặp lại';

  @override
  String get settingsShortcutFocusSearch => 'Chuyển tới tìm kiếm';

  @override
  String get settingsShortcutGoLibrary => 'Đến Thư viện';

  @override
  String get settingsShortcutGoPlaylists => 'Đến Danh sách phát';

  @override
  String get settingsShortcutGoSearch => 'Đến Tìm kiếm';

  @override
  String get settingsShortcutGoStats => 'Đến Thống kê';

  @override
  String get settingsShortcutGoSettings => 'Đến Cài đặt';

  @override
  String settingsShortcutLibraryTabs(
    String albums,
    String artists,
    String tracks,
  ) {
    return 'Thẻ thư viện: $albums, $artists, $tracks';
  }

  @override
  String get settingsShortcutLibraryAlbums => 'Thẻ thư viện: Album';

  @override
  String get settingsShortcutLibraryArtists => 'Thẻ thư viện: Nghệ sĩ';

  @override
  String get settingsShortcutLibraryTracks => 'Thẻ thư viện: Bài hát';

  @override
  String get settingsShortcutToggleQueuePane => 'Bật/tắt bảng Tiếp theo';

  @override
  String get settingsShortcutToggleLyricsPane => 'Bật/tắt bảng lời bài hát';

  @override
  String get settingsShortcutToggleFullPlayer =>
      'Bật/tắt trình phát toàn màn hình';

  @override
  String get settingsShortcutToggleMiniPlayer => 'Bật/tắt trình phát thu nhỏ';

  @override
  String get settingsShortcutRescanLibrary => 'Quét lại thư viện';

  @override
  String get settingsShortcutShortcutsSheet => 'Hiện phím tắt';

  @override
  String get settingsShortcutQuit => 'Thoát';

  @override
  String get settingsShortcutBack => 'Quay lại';

  @override
  String get settingsShortcutUndo => 'Hoàn tác chỉnh sửa cuối';

  @override
  String get settingsShortcutCloseLayer => 'Đóng lớp trên cùng';

  @override
  String get settingsShortcutPlayItem => 'Phát mục đang chọn';

  @override
  String get settingsShortcutAddToQueue => 'Thêm vào hàng đợi';

  @override
  String get settingsShortcutPlayNext => 'Phát tiếp theo';

  @override
  String get settingsShortcutOpenItem => 'Mở mục đang chọn';

  @override
  String get settingsShortcutAddToFavorites => 'Thêm hoặc bỏ yêu thích';

  @override
  String get settingsShortcutAddToPlaylist => 'Thêm vào danh sách phát';

  @override
  String get settingsShortcutEditTags => 'Sửa thẻ';

  @override
  String get settingsShortcutRemoveItem => 'Xóa mục đang chọn';

  @override
  String get settingsShortcutRemoveFromLibrary => 'Xóa khỏi thư viện';

  @override
  String get settingsShortcutSelectAll => 'Chọn tất cả mục hiển thị';

  @override
  String get settingsShortcutContextMenu => 'Mở menu ngữ cảnh';

  @override
  String settingsShortcutMoveItemUpDown(String up, String down) {
    return '$up / $down';
  }

  @override
  String get settingsShortcutMoveItemUp => 'Di chuyển mục đang chọn lên';

  @override
  String get settingsShortcutMoveItemDown => 'Di chuyển mục đang chọn xuống';

  @override
  String get settingsShortcutRenamePlaylist => 'Đổi tên danh sách phát';

  @override
  String get libraryFilterAlbumsHint => 'Lọc album';

  @override
  String get libraryFilterArtistsHint => 'Lọc nghệ sĩ';

  @override
  String get libraryFilterTracksHint => 'Lọc bài hát';

  @override
  String get libraryClearFilter => 'Xóa bộ lọc';

  @override
  String get libraryFiltered => 'Đã lọc';

  @override
  String get librarySortAlbums => 'Sắp xếp album';

  @override
  String get libraryFiltersSortTooltip => 'Bộ lọc và sắp xếp';

  @override
  String get libraryClearFilters => 'Xóa các bộ lọc';

  @override
  String get libraryNoAlbumsMatch => 'Không có album nào khớp bộ lọc';

  @override
  String get libraryNoArtistsMatch => 'Không có nghệ sĩ nào khớp bộ lọc';

  @override
  String get libraryNoTracksMatch => 'Không có bài hát nào khớp bộ lọc';

  @override
  String get libraryRescan => 'Quét lại thư viện';

  @override
  String get libraryCancelScan => 'Hủy quét';

  @override
  String scanScanning(String phase, int scanned, int total) {
    String _temp0 = intl.Intl.selectLogic(phase, {
      'discovering': 'Đang tìm tệp',
      'scanning': 'Đang đọc thẻ',
      'covers': 'Đang tìm ảnh bìa',
      'replaygain': 'Đang đo ReplayGain',
      'other': 'Đang quét tệp',
    });
    return '$_temp0 · $scanned trên $total';
  }

  @override
  String scanUpToDate(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bài hát',
      one: '1 bài hát',
    );
    return 'Thư viện đã cập nhật · $_temp0';
  }

  @override
  String get scanCancelled => 'Đã hủy quét';

  @override
  String get libraryFilterFavorites => 'Yêu thích';

  @override
  String get libraryFilterHiRes => 'Hi-res';

  @override
  String get libraryFilterLossless => 'Lossless';

  @override
  String get libraryFilterDsd => 'DSD';

  @override
  String get libraryFilterRecentlyAdded => 'Mới thêm gần đây';

  @override
  String get librarySortDateAdded => 'Ngày thêm';

  @override
  String get librarySortName => 'Tên';

  @override
  String get librarySortArtist => 'Nghệ sĩ';

  @override
  String get librarySortYear => 'Năm';

  @override
  String get librarySortLastPlayed => 'Phát gần nhất';

  @override
  String get librarySortPlayCount => 'Số lần phát';

  @override
  String get librarySortAscending => 'Sắp xếp tăng dần';

  @override
  String get librarySortDescending => 'Sắp xếp giảm dần';

  @override
  String get librarySortOrderOldest => 'Cũ nhất';

  @override
  String get librarySortOrderNewest => 'Mới nhất';

  @override
  String get librarySortOrderFewest => 'Ít nhất';

  @override
  String get librarySortOrderMost => 'Nhiều nhất';

  @override
  String get librarySortOrderAZ => 'A–Z';

  @override
  String get librarySortOrderZA => 'Z–A';

  @override
  String get libraryViewGrid => 'Lưới';

  @override
  String get libraryViewList => 'Danh sách';

  @override
  String get libraryNothingToPlay => 'Không có gì để phát';

  @override
  String libraryPlayAlbumsShown(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Phát $count album đang hiện',
      one: 'Phát album đang hiện',
    );
    return '$_temp0';
  }

  @override
  String libraryShuffleAlbumsShown(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Phát ngẫu nhiên $count album đang hiện',
      one: 'Phát ngẫu nhiên album đang hiện',
    );
    return '$_temp0';
  }

  @override
  String libraryPlayTracksShown(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Phát $count bài hát đang hiện',
      one: 'Phát bài hát đang hiện',
    );
    return '$_temp0';
  }

  @override
  String libraryShuffleTracksShown(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Phát ngẫu nhiên $count bài hát đang hiện',
      one: 'Phát ngẫu nhiên bài hát đang hiện',
    );
    return '$_temp0';
  }

  @override
  String librarySelectedCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Đã chọn $count',
      one: 'Đã chọn 1',
    );
    return '$_temp0';
  }

  @override
  String get libraryClearSelection => 'Bỏ chọn';

  @override
  String albumDisc(int number) {
    return 'Đĩa $number';
  }

  @override
  String artistAlbumCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count album',
      one: '1 album',
    );
    return '$_temp0';
  }

  @override
  String get artistMostPlayed => 'Phát nhiều nhất';

  @override
  String get artistShowAll => 'Hiện tất cả';

  @override
  String get artistShowLess => 'Thu gọn';

  @override
  String get artistNotFound => 'Nghệ sĩ này không còn trong thư viện';

  @override
  String get artistNoAlbums => 'Không có album';

  @override
  String get actionRefreshPicture => 'Làm mới ảnh';

  @override
  String get actionScanReplayGain => 'Quét ReplayGain';

  @override
  String get onboardingTitle => 'Thêm nhạc của bạn';

  @override
  String get onboardingAndroidTitle => 'Cho phép truy cập nhạc';

  @override
  String get onboardingAndroidBody =>
      'Azurose đọc nhạc trên thiết bị này và giữ thư viện luôn cập nhật.';

  @override
  String get onboardingAndroidAllow => 'Cho phép truy cập';

  @override
  String get onboardingAndroidDeniedBody =>
      'Azurose không thể đọc nhạc khi chưa được cấp quyền. Hãy thử lại hoặc cho phép trong cài đặt Android.';

  @override
  String get onboardingAndroidRefreshFailedBody =>
      'Azurose không làm mới được thư viện nhạc. Hãy thử lại.';

  @override
  String get onboardingIosTitle => 'Thêm nhạc của bạn';

  @override
  String get onboardingIosBody =>
      'Chọn một thư mục, thêm từng tệp, hoặc sao chép tệp vào thư mục Azurose trong ứng dụng Tệp. Định dạng hỗ trợ: FLAC, ALAC, AAC, MP3, WAV và AIFF.';

  @override
  String get onboardingIosChooseFolder => 'Chọn thư mục…';

  @override
  String get iosUnsupportedFormatLabel => 'Không hỗ trợ trên iOS';

  @override
  String get onboardingBody =>
      'Azurose đọc các thư mục bạn chọn và giữ chúng luôn cập nhật.';

  @override
  String get onboardingChooseFolders => 'Chọn thư mục';

  @override
  String get onboardingSkip => 'Bỏ qua lúc này';

  @override
  String get onboardingPickFailedBody =>
      'Azurose không mở được hộp chọn thư mục. Hãy thử lại.';

  @override
  String get onboardingPickerUnavailableBody =>
      'Hộp chọn thư mục của hệ thống không khả dụng ở đây. Hãy bỏ qua lúc này — bạn có thể thêm nhạc sau.';

  @override
  String get libraryEmptyScanning => 'Đang quét';

  @override
  String get libraryEmptyScanningBody =>
      'Nhạc của bạn sẽ hiện ở đây khi quét thấy.';

  @override
  String get libraryLoadErrorBody =>
      'Hãy thử lại. Khởi động lại Azurose nếu vẫn tiếp diễn.';

  @override
  String get commonCopyDetails => 'Sao chép chi tiết';

  @override
  String get commonDismiss => 'Bỏ qua';

  @override
  String get restoredTitle => 'Đã khôi phục thư viện từ bản sao lưu';

  @override
  String get restoredBody =>
      'Tệp thư viện bị hỏng nên Azurose đã khôi phục bản tốt gần nhất. Hãy quét lại để cập nhật các thay đổi gần đây.';

  @override
  String get restoredRescan => 'Quét lại';

  @override
  String get libraryAddMusicFailed =>
      'Azurose không mở được hộp chọn thư mục. Hãy thử lại.';

  @override
  String get libraryAddFilesFailed =>
      'Azurose không thêm được các tệp đó. Hãy thử lại.';

  @override
  String get libraryAddMusicUnavailable =>
      'Hộp chọn thư mục của hệ thống không khả dụng ở đây.';

  @override
  String get statsRangeWeek => 'Tuần';

  @override
  String get statsRange4Weeks => '4 tuần';

  @override
  String get statsRange6Months => '6 tháng';

  @override
  String get statsRangeLifetime => 'Toàn bộ';

  @override
  String get statsPickMonthOrYear => 'Chọn tháng hoặc năm…';

  @override
  String get statsPickTitle => 'Chọn tháng hoặc năm';

  @override
  String get statsMonthLabel => 'Tháng';

  @override
  String get statsYearLabel => 'Năm';

  @override
  String get statsPreviousMonth => 'Tháng trước';

  @override
  String get statsNextMonth => 'Tháng sau';

  @override
  String get statsPreviousYear => 'Năm trước';

  @override
  String get statsNextYear => 'Năm sau';

  @override
  String get statsShow => 'Hiện';

  @override
  String get statsTabOverview => 'Tổng quan';

  @override
  String get statsTabTracks => 'Bài hát';

  @override
  String get statsTabArtists => 'Nghệ sĩ';

  @override
  String get statsTabAlbums => 'Album';

  @override
  String get statsTabHistory => 'Lịch sử';

  @override
  String get statsOpenRecap => 'Mở tổng kết';

  @override
  String statsDueRecapTitle(String period) {
    return 'Tổng kết $period';
  }

  @override
  String get statsKpiListenTime => 'Thời gian nghe';

  @override
  String get statsKpiPlays => 'Lượt phát';

  @override
  String get statsKpiTracks => 'Bài hát';

  @override
  String get statsKpiArtists => 'Nghệ sĩ';

  @override
  String get statsKpiAlbums => 'Album';

  @override
  String get statsKpiActiveDays => 'Ngày hoạt động';

  @override
  String statsKpiBestStreak(int count) {
    return 'Chuỗi $count ngày tốt nhất';
  }

  @override
  String statsDeltaVsPrevious(String change) {
    return '$change so với kỳ trước';
  }

  @override
  String get statsActivity => 'Hoạt động';

  @override
  String get statsActivityPerDay => 'Thời gian nghe mỗi ngày';

  @override
  String get statsActivityPerMonth => 'Thời gian nghe mỗi tháng';

  @override
  String get statsActivityPerYear => 'Thời gian nghe mỗi năm';

  @override
  String get statsWhenYouListen => 'Khi nào bạn nghe';

  @override
  String get statsWeekdays => 'Các ngày trong tuần';

  @override
  String get statsTopArtists => 'Nghệ sĩ hàng đầu';

  @override
  String get statsTopTracks => 'Bài hát hàng đầu';

  @override
  String get statsTopAlbums => 'Album hàng đầu';

  @override
  String get statsSeeAll => 'Xem tất cả';

  @override
  String statsPlaysLine(int plays, String time) {
    String _temp0 = intl.Intl.pluralLogic(
      plays,
      locale: localeName,
      other: '$plays lượt phát',
      one: '1 lượt phát',
    );
    return '$_temp0 · $time';
  }

  @override
  String get statsListenerType => 'Kiểu người nghe';

  @override
  String statsBusiestDay(String date, String time) {
    return 'Ngày nghe nhiều nhất: $date · $time';
  }

  @override
  String statsNewArtists(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Phát hiện $count nghệ sĩ mới',
      one: 'Phát hiện 1 nghệ sĩ mới',
    );
    return '$_temp0';
  }

  @override
  String get statsSources => 'Nguồn';

  @override
  String statsSourceLine(String source, String count, int pct) {
    return '$source · $count ($pct%)';
  }

  @override
  String get statsSourcesLabel => 'Nguồn các lượt nghe của bạn';

  @override
  String get statsPersonaNightOwl => 'Cú đêm';

  @override
  String get statsPersonaNightOwlDescription =>
      'Phần lớn nhạc của bạn phát sau khi trời tối.';

  @override
  String get statsPersonaEarlyBird => 'Người dậy sớm';

  @override
  String get statsPersonaEarlyBirdDescription =>
      'Bạn bắt đầu ngày mới với nhạc đã phát sẵn.';

  @override
  String get statsPersonaLoyalist => 'Người trung thành';

  @override
  String get statsPersonaLoyalistDescription =>
      'Bạn biết mình yêu gì và luôn quay lại với nó.';

  @override
  String get statsPersonaExplorer => 'Nhà khám phá';

  @override
  String get statsPersonaExplorerDescription =>
      'Luôn tìm kiếm điều bạn chưa từng nghe.';

  @override
  String get statsPersonaMarathoner => 'Người nghe marathon';

  @override
  String get statsPersonaMarathonerDescription =>
      'Những phiên dài, gần như không nghỉ.';

  @override
  String get statsPersonaEclectic => 'Người đa phong cách';

  @override
  String get statsPersonaEclecticDescription =>
      'Không âm thanh nào giữ bạn lâu.';

  @override
  String get statsSourceLocal => 'Azurose';

  @override
  String get statsSourceSpotify => 'Spotify';

  @override
  String get statsSourceAppleMusic => 'Apple Music';

  @override
  String get statsSourceLastFm => 'Last.fm';

  @override
  String get statsSourceListenBrainz => 'ListenBrainz';

  @override
  String get statsSourceYouTubeMusic => 'YouTube Music';

  @override
  String get statsCalculating => 'Đang tính…';

  @override
  String get statsNoListensTitle => 'Chưa có lượt nghe';

  @override
  String get statsNoListensBody =>
      'Một lượt nghe được tính khi bạn phát ít nhất nửa bài hoặc bốn phút. Các lượt phát trong Azurose được ghi ở đây tự động, hoặc bạn có thể nhập lịch sử từ dịch vụ khác.';

  @override
  String get statsNoListensPeriodTitle => 'Không có gì ở đây';

  @override
  String get statsNoListensPeriodBody =>
      'Không có lượt nghe trong kỳ này. Hãy chọn kỳ khác ở trên.';

  @override
  String get statsHistoryOffTitle => 'Lịch sử nghe đang tắt';

  @override
  String get statsHistoryOffBody =>
      'Hãy bật để xem thống kê. Các lượt phát mới không được ghi khi tắt; lịch sử hiện có vẫn được giữ.';

  @override
  String get statsTurnOnHistory => 'Bật lịch sử nghe';

  @override
  String get statsErrorTitle => 'Không đọc được lịch sử';

  @override
  String get statsErrorBody =>
      'Không đọc được lịch sử nghe của bạn. Hãy thử lại.';

  @override
  String statsImporting(String file) {
    return 'Đang nhập $file…';
  }

  @override
  String get statsRecentListens => 'Lượt nghe gần đây';

  @override
  String get statsNoRecentListens => 'Chưa có lượt nghe.';

  @override
  String get statsImportedListens => 'Lượt nghe đã nhập';

  @override
  String get statsClearSourceAction => 'Xóa';

  @override
  String get statsClearSourceTitle => 'Xóa các lượt nghe đã nhập?';

  @override
  String statsClearSourceBody(int count, String source) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'toàn bộ $count lượt nghe',
      one: '1 lượt nghe',
    );
    return 'Việc này xóa $_temp0 đã nhập từ $source. Hãy xuất trước nếu bạn muốn giữ bản sao.';
  }

  @override
  String statsClearSourceBodyAll(String source) {
    return 'Việc này xóa mọi lượt nghe đã nhập từ $source trong toàn bộ lịch sử. Hãy xuất trước nếu bạn muốn giữ bản sao.';
  }

  @override
  String get statsLastImport => 'Lần nhập gần nhất';

  @override
  String get statsImportFileUnknownFormat => 'định dạng không rõ';

  @override
  String statsImportFileLine(
    String name,
    String format,
    int listens,
    int skipped,
  ) {
    String _temp0 = intl.Intl.pluralLogic(
      listens,
      locale: localeName,
      other: '$listens lượt nghe',
      one: '1 lượt nghe',
    );
    return '$name · $format · $_temp0 · $skipped bị bỏ qua';
  }

  @override
  String statsImportSummary(int added, int duplicates, int matched) {
    String _temp0 = intl.Intl.pluralLogic(
      added,
      locale: localeName,
      other: 'Đã thêm $added',
      one: 'Đã thêm 1',
    );
    String _temp1 = intl.Intl.pluralLogic(
      duplicates,
      locale: localeName,
      other: '$duplicates trùng lặp',
      one: '1 trùng lặp',
    );
    return '$_temp0 · $_temp1 · $matched khớp với bài trong thư viện';
  }

  @override
  String get statsJustNow => 'vừa xong';

  @override
  String statsMinutesAgo(int minutes) {
    return '$minutes phút trước';
  }

  @override
  String statsHoursAgo(int hours) {
    return '$hours giờ trước';
  }

  @override
  String statsDaysAgo(int days) {
    return '$days ngày trước';
  }

  @override
  String get statsWeekdayMon => 'T2';

  @override
  String get statsWeekdayTue => 'T3';

  @override
  String get statsWeekdayWed => 'T4';

  @override
  String get statsWeekdayThu => 'T5';

  @override
  String get statsWeekdayFri => 'T6';

  @override
  String get statsWeekdaySat => 'T7';

  @override
  String get statsWeekdaySun => 'CN';

  @override
  String statsActivityChartLabel(String unit, String peak) {
    return 'Biểu đồ hoạt động: thời gian nghe mỗi $unit. Nghe nhiều nhất: $peak.';
  }

  @override
  String statsClockChartLabel(String hour, String time) {
    return 'Biểu đồ đồng hồ nghe: giờ nghe nhiều nhất $hour, $time.';
  }

  @override
  String statsWeekdaysChartLabel(String day, String time) {
    return 'Biểu đồ ngày trong tuần: ngày nghe nhiều nhất $day, $time.';
  }

  @override
  String get statsRecapPreparing => 'Đang chuẩn bị tổng kết';

  @override
  String get statsRecapEmptyTitle => 'Chưa đủ lượt nghe';

  @override
  String get statsRecapEmptyBody =>
      'Hãy phát vài bài và tổng kết sẽ dần đầy lên.';

  @override
  String get statsRecapErrorTitle => 'Không tạo được tổng kết';

  @override
  String get statsRecapErrorBody =>
      'Không chuẩn bị được tổng kết của bạn. Hãy thử lại.';

  @override
  String statsRecapProgressLabel(int current, int total) {
    return 'Trang tổng kết $current trên $total';
  }

  @override
  String get statsRecapPreviousSlide => 'Trang trước';

  @override
  String get statsRecapNextSlide => 'Trang sau';

  @override
  String get statsRecapCloseTooltip => 'Đóng tổng kết';

  @override
  String statsRecapYourRecap(String period) {
    return 'Tổng kết $period của bạn';
  }

  @override
  String statsRecapIntroBody(int plays, int artists, String period) {
    String _temp0 = intl.Intl.pluralLogic(
      plays,
      locale: localeName,
      other: '$plays lượt phát',
      one: '1 lượt phát',
    );
    String _temp1 = intl.Intl.pluralLogic(
      artists,
      locale: localeName,
      other: '$artists nghệ sĩ',
      one: '1 nghệ sĩ',
    );
    return '$_temp0 qua $_temp1. Đây là âm thanh trong $period của bạn.';
  }

  @override
  String get statsRecapTapHint =>
      'Nhấn sang phải để tiếp tục, sang trái để quay lại. Esc để đóng.';

  @override
  String get statsRecapMinutesLabel => 'Số phút đã nghe';

  @override
  String statsRecapDaysOfMusic(String days) {
    return 'tức $days ngày nhạc';
  }

  @override
  String statsRecapHoursOfMusic(String hours) {
    return 'tức $hours giờ nhạc';
  }

  @override
  String statsRecapDifferentTracks(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bài hát khác nhau',
      one: '1 bài hát khác nhau',
    );
    return '$_temp0';
  }

  @override
  String get statsRecapFirstListenKicker => 'Lượt nghe đầu tiên';

  @override
  String get statsRecapTopArtistKicker => 'Nghệ sĩ bạn nghe nhiều nhất';

  @override
  String get statsRecapTopTrackKicker => 'Bài hát bạn nghe nhiều nhất';

  @override
  String get statsRecapTopAlbumsKicker => 'Album hàng đầu';

  @override
  String get statsRecapMonthByMonthKicker => 'Từng tháng';

  @override
  String statsRecapBiggestMonth(String name) {
    return '$name là tháng lớn nhất của bạn';
  }

  @override
  String get statsRecapClockKicker => 'Đồng hồ nghe';

  @override
  String statsRecapClockBody(String hour) {
    return 'Bạn nghe nhiều nhất khoảng $hour:00';
  }

  @override
  String get statsRecapHabitsKicker => 'Cách bạn đã nghe';

  @override
  String statsHabitBusiestDay(String time) {
    return 'ngày nghe nhiều nhất · $time';
  }

  @override
  String get statsHabitLongestStreak => 'chuỗi dài nhất liên tiếp';

  @override
  String get statsHabitDaysWithMusic => 'ngày có nhạc';

  @override
  String get statsHabitNewArtists => 'nghệ sĩ mới phát hiện';

  @override
  String statsRecapInReview(String period) {
    return 'Nhìn lại $period';
  }

  @override
  String get statsRecapOpenStats => 'Mở thống kê';

  @override
  String get statsRecapDone => 'Xong';

  @override
  String get statsDismissRecapCard => 'Bỏ qua thẻ tổng kết';

  @override
  String get statsTurnOnFailed => 'Không bật được lịch sử nghe. Hãy thử lại.';

  @override
  String get statsActionFailed => 'Không thực hiện được. Hãy thử lại.';

  @override
  String get statsUnitDay => 'ngày';

  @override
  String get statsUnitMonth => 'tháng';

  @override
  String get statsUnitYear => 'năm';

  @override
  String get statsPeriodThisWeek => 'Tuần này';

  @override
  String get statsPeriodLast4Weeks => '4 tuần qua';

  @override
  String get statsPeriodLast6Months => '6 tháng qua';

  @override
  String statsDurationHours(String hours) {
    return '$hours giờ';
  }

  @override
  String statsDurationMinutes(String minutes) {
    return '$minutes phút';
  }

  @override
  String get commonSave => 'Lưu';

  @override
  String get commonCreate => 'Tạo';

  @override
  String get commonKeep => 'Giữ';

  @override
  String get commonRemove => 'Xóa';

  @override
  String get commonDiscard => 'Bỏ';

  @override
  String get commonClose => 'Đóng';

  @override
  String get commonReset => 'Đặt lại';

  @override
  String get commonChooseImage => 'Chọn ảnh…';

  @override
  String get commonSearchOnline => 'Tìm trên mạng';

  @override
  String get commonAdded => 'Đã thêm';

  @override
  String get commonRemoved => 'Đã xóa';

  @override
  String get commonNoMatches => 'Không có kết quả';

  @override
  String get commonSaveFailed => 'Đã xảy ra lỗi. Hãy thử lại.';

  @override
  String missingTracksBanner(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bài hát bị thiếu trong các thư mục',
      one: '1 bài hát bị thiếu trong các thư mục',
    );
    return '$_temp0';
  }

  @override
  String get missingTracksReview => 'Xem lại';

  @override
  String get missingTracksDialogTitle => 'Xóa các bài bị thiếu?';

  @override
  String get missingTracksDialogBody =>
      'Azurose không tìm thấy các tệp này nữa. Xóa chúng cũng xóa khỏi danh sách phát. Các tệp khác không bị ảnh hưởng.';

  @override
  String get missingTracksRoots => 'Đã tìm trong các thư mục:';

  @override
  String get missingTracksKept => 'Đã giữ các bài bị thiếu';

  @override
  String get coverPickerTitle => 'Đổi ảnh bìa';

  @override
  String get coverPickerArtist => 'Nghệ sĩ';

  @override
  String get coverPickerAlbum => 'Album';

  @override
  String get coverPickerSearch =>
      'Tìm ảnh bìa của album này trên các dịch vụ đã bật';

  @override
  String get coverPickerSearching => 'Đang tìm…';

  @override
  String coverPickerFound(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Tìm thấy $count ảnh bìa',
      one: 'Tìm thấy 1 ảnh bìa',
      zero: 'Không tìm thấy ảnh bìa',
    );
    return '$_temp0';
  }

  @override
  String get coverPickerChooseFile => 'Chọn ảnh…';

  @override
  String get coverPickerReset => 'Đặt lại ảnh bìa';

  @override
  String get coverPickerResetDescription =>
      'Xóa ảnh bìa đã lưu đệm để dùng lại ảnh trong tệp.';

  @override
  String get coverPickerApplyFailed => 'Không đặt được ảnh bìa.';

  @override
  String get lyricPickerTitle => 'Chọn lời bài hát';

  @override
  String get lyricPickerNoResults => 'Không tìm thấy lời bài hát cho bài này.';

  @override
  String get lyricPickerSynced => 'Đồng bộ';

  @override
  String get lyricPickerPlain => 'Văn bản thuần';

  @override
  String get lyricPickerInstrumental => 'Nhạc không lời';

  @override
  String get lyricPickerApply => 'Dùng lời này';

  @override
  String get lyricPickerApplied => 'Đã lưu lời bài hát';

  @override
  String get lyricPickerFailed => 'Không lưu được lời bài hát.';

  @override
  String get lyricPickerFetch => 'Tải lời bài hát…';

  @override
  String get lyricsBatchTitle => 'Tải lời bài hát cho thư viện';

  @override
  String get lyricsBatchBody =>
      'Azurose tìm trên các nguồn đã bật cho mọi bài hát trong các thư mục này.';

  @override
  String get lyricsBatchFolders => 'Thư mục';

  @override
  String get lyricsBatchAddFolder => 'Thêm thư mục…';

  @override
  String get lyricsBatchNoProviders =>
      'Hãy bật ít nhất một nguồn lời bài hát trong Nguồn trực tuyến.';

  @override
  String get lyricsBatchNoTargets => 'Hãy thêm ít nhất một thư mục.';

  @override
  String get lyricsBatchSaveTarget => 'Ghi lời bài hát vào';

  @override
  String get lyricsBatchSidecar => 'Tệp .lrc bên cạnh mỗi bài';

  @override
  String get lyricsBatchEmbed => 'Thẻ lời bài hát của tệp';

  @override
  String get lyricsBatchBoth => 'Cả hai';

  @override
  String get lyricsBatchSkip => 'Bỏ qua bài đã có lời';

  @override
  String get lyricsBatchStart => 'Bắt đầu';

  @override
  String get lyricsBatchCancel => 'Hủy lô';

  @override
  String get lyricsBatchDiscovering => 'Đang tìm tệp âm thanh…';

  @override
  String lyricsBatchProgress(int processed, int total) {
    return '$processed trên $total';
  }

  @override
  String lyricsBatchRunning(int processed, int total) {
    return 'Đang tải lời bài hát · $processed trên $total';
  }

  @override
  String get lyricsBatchFinishedTitle => 'Đã hoàn tất tải lời bài hát';

  @override
  String get lyricsBatchCancelledTitle => 'Đã hủy tải lời bài hát';

  @override
  String lyricsBatchSummary(
    int synced,
    int plain,
    int skipped,
    int notFound,
    int failed,
  ) {
    return '$synced đồng bộ · $plain thuần · $skipped bỏ qua · $notFound không thấy · $failed lỗi';
  }

  @override
  String get lyricsBatchMinimize => 'Thu nhỏ';

  @override
  String get tagEditorTitle => 'Sửa thẻ';

  @override
  String tagEditorTitleCount(int count) {
    return 'Sửa thẻ · $count bài hát';
  }

  @override
  String get tagEditorDescription =>
      'Chỉ các trường đã thay đổi mới được ghi vào tệp.';

  @override
  String get tagFieldTitle => 'Tên bài';

  @override
  String get tagFieldArtist => 'Nghệ sĩ';

  @override
  String get tagFieldAlbum => 'Album';

  @override
  String get tagFieldAlbumArtist => 'Nghệ sĩ album';

  @override
  String get tagFieldYear => 'Năm';

  @override
  String get tagFieldTrack => 'Số bài';

  @override
  String get tagFieldDisc => 'Số đĩa';

  @override
  String get tagFieldCover => 'Ảnh bìa';

  @override
  String get tagFieldLyrics => 'Lời bài hát';

  @override
  String get tagLyricsClear => 'Xóa lời bài hát';

  @override
  String get tagSaveFailed => 'Không lưu được một số tệp:';

  @override
  String tagSaved(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Đã lưu $count thẻ',
      one: 'Đã lưu thẻ',
    );
    return '$_temp0';
  }

  @override
  String get tagDiscardTitle => 'Bỏ các thay đổi?';

  @override
  String get tagDiscardBody => 'Các chỉnh sửa chưa lưu sẽ mất.';

  @override
  String get tagDiscardKeep => 'Tiếp tục sửa';

  @override
  String get tagInvalidNumber => 'Hãy nhập số nguyên.';

  @override
  String get tagNothingChanged => 'Không có gì để lưu.';

  @override
  String get smartEditorNew => 'Danh sách phát thông minh mới';

  @override
  String get smartEditorEdit => 'Sửa danh sách phát thông minh';

  @override
  String get smartName => 'Tên';

  @override
  String get smartNameRequired => 'Hãy nhập tên';

  @override
  String get smartMatch => 'Khớp';

  @override
  String get smartMatchAll => 'Tất cả';

  @override
  String get smartMatchAny => 'Bất kỳ';

  @override
  String get smartMatchSuffix => 'quy tắc sau';

  @override
  String get smartAddRule => 'Thêm quy tắc';

  @override
  String get smartRemoveRule => 'Xóa quy tắc này';

  @override
  String get smartOrder => 'Thứ tự';

  @override
  String get smartLimit => 'Giới hạn';

  @override
  String get smartLimitNone => 'Không';

  @override
  String get smartSortAlbum => 'Thứ tự album';

  @override
  String get smartSortAddedDesc => 'Mới thêm gần đây';

  @override
  String get smartSortPlaysDesc => 'Phát nhiều nhất';

  @override
  String get smartSortPlayedDesc => 'Phát gần nhất';

  @override
  String get smartSortTitle => 'Tên (A–Z)';

  @override
  String get smartSortRandom => 'Ngẫu nhiên';

  @override
  String get smartFieldTitle => 'Tên bài';

  @override
  String get smartFieldArtist => 'Nghệ sĩ';

  @override
  String get smartFieldAlbum => 'Album';

  @override
  String get smartFieldCodec => 'Định dạng';

  @override
  String get smartFieldBits => 'Độ sâu bit';

  @override
  String get smartFieldRate => 'Tần số lấy mẫu';

  @override
  String get smartFieldYear => 'Năm';

  @override
  String get smartFieldDuration => 'Độ dài';

  @override
  String get smartFieldPlays => 'Lượt phát';

  @override
  String get smartFieldPlayed => 'Phát gần nhất';

  @override
  String get smartFieldAdded => 'Ngày thêm';

  @override
  String get smartFieldLiked => 'Yêu thích';

  @override
  String get smartOpContains => 'chứa';

  @override
  String get smartOpNotContains => 'không chứa';

  @override
  String get smartOpIs => 'là';

  @override
  String get smartOpIsNot => 'không là';

  @override
  String get smartOpGte => 'ít nhất';

  @override
  String get smartOpLte => 'nhiều nhất';

  @override
  String get smartOpEq => 'bằng';

  @override
  String get smartOpWithin => 'trong vòng';

  @override
  String get smartOpNotWithin => 'không trong vòng';

  @override
  String get smartOpNever => 'chưa bao giờ';

  @override
  String get smartOpYes => 'có';

  @override
  String get smartOpNo => 'không';

  @override
  String get smartRuleValue => 'Giá trị';

  @override
  String get playlistsSmartSection => 'Danh sách phát thông minh';

  @override
  String get playlistsCustomSection => 'Danh sách phát';

  @override
  String get playlistsEmpty => 'Chưa có danh sách phát';

  @override
  String get playlistsEmptyBody => 'Tạo một danh sách bằng Danh sách phát mới.';

  @override
  String get playlistCreateTitle => 'Danh sách phát mới';

  @override
  String get playlistRenameTitle => 'Đổi tên danh sách phát';

  @override
  String get playlistName => 'Tên danh sách phát';

  @override
  String playlistDeleteTitle(String name) {
    return 'Xóa “$name”?';
  }

  @override
  String get playlistDeleteBody =>
      'Danh sách phát sẽ bị xóa; các tệp nhạc vẫn giữ nguyên.';

  @override
  String playlistSongs(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bài hát',
      one: '1 bài hát',
      zero: 'Không có bài hát',
    );
    return '$_temp0';
  }

  @override
  String get shortcutsDialogTitle => 'Phím tắt';

  @override
  String get shortcutsSearch => 'Tìm phím tắt';

  @override
  String get shortcutsNoMatches => 'Không có phím tắt phù hợp';

  @override
  String get shortcutsOpen => 'Mở bảng phím tắt';

  @override
  String get shortcutsSheetDescription =>
      'Mọi thao tác, trong một danh sách có thể tìm kiếm.';

  @override
  String get audioPanelTitle => 'Âm thanh';

  @override
  String get audioPanelBitPerfect => 'Trạng thái bit-perfect';

  @override
  String get audioPanelRefresh => 'Làm mới thiết bị';

  @override
  String get audioPanelEqualizer => 'Mở bộ cân bằng';

  @override
  String audioPanelEqualizerProfile(String name) {
    return 'Cấu hình: $name';
  }

  @override
  String get audioPanelOpenSettings => 'Cài đặt âm thanh';

  @override
  String get audioPanelNotDirect => 'Đầu ra chia sẻ';

  @override
  String get audioPanelDirect => 'Đầu ra trực tiếp';

  @override
  String get lyricsBatchOpen => 'Tải lời bài hát…';

  @override
  String get lyricsBatchOpenDescription =>
      'Tìm trên các nguồn đã bật cho mọi bài hát trong thư mục của bạn.';

  @override
  String confirmRemoveAlbumsTitle(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count album',
      one: 'album này',
    );
    return 'Xóa $_temp0 khỏi thư viện?';
  }

  @override
  String get confirmRemoveAlbumsBody =>
      'Các tệp nhạc vẫn giữ nguyên. Nếu thư mục vẫn nằm trong thư viện, lần quét lại sẽ thêm chúng trở lại.';

  @override
  String get addToPlaylistTitle => 'Thêm vào danh sách phát';

  @override
  String get addToPlaylistNew => 'Danh sách phát mới…';

  @override
  String get addToPlaylistSearch => 'Tìm danh sách phát';

  @override
  String addToPlaylistAdded(String name) {
    return 'Đã thêm “$name”';
  }

  @override
  String addToPlaylistRemoved(String name) {
    return 'Đã bỏ khỏi “$name”';
  }

  @override
  String get commonDelete => 'Xóa';

  @override
  String playlistDeleted(String name) {
    return 'Đã xóa “$name”';
  }

  @override
  String get playlistsFavorites => 'Yêu thích';

  @override
  String get pickerTypeImagePath => 'Nhập đường dẫn ảnh';

  @override
  String get pickerImagePathLabel => 'Đường dẫn ảnh';

  @override
  String get pickerTypeFolderPath => 'Nhập đường dẫn thư mục';

  @override
  String get pickerFolderPathLabel => 'Đường dẫn thư mục';

  @override
  String get pickerUnavailableBody =>
      'Hộp chọn của hệ thống không khả dụng ở đây.';

  @override
  String get coverPickerSearchFailed => 'Không tìm được ảnh bìa.';

  @override
  String get lyricPickerSearchFailed => 'Không tìm được lời bài hát.';

  @override
  String get bitPerfectReasonVolume => 'Âm lượng được áp dụng kỹ thuật số';

  @override
  String get bitPerfectReasonEqualizer => 'Bộ cân bằng đang bật';

  @override
  String get bitPerfectReasonReplayGain => 'ReplayGain đang được áp dụng';

  @override
  String get bitPerfectReasonResampling => 'Tần số lấy mẫu bị đổi';

  @override
  String get bitPerfectReasonChannelMixing => 'Các kênh bị trộn';

  @override
  String get bitPerfectReasonBitDepthReduction => 'Độ sâu bit bị giảm';

  @override
  String get bitPerfectReasonLossyCodec => 'Nguồn là âm thanh nén mất dữ liệu';

  @override
  String get bitPerfectReasonSharedOutput => 'Đầu ra được chia sẻ';

  @override
  String get bitPerfectReasonHardwareUnavailable =>
      'Phần cứng trực tiếp không khả dụng';

  @override
  String get bitPerfectReasonOther =>
      'Một công đoạn khác làm thay đổi tín hiệu';

  @override
  String get playlistReorderHandle => 'Kéo để sắp xếp';

  @override
  String playlistDetailSubtitle(num count, Object duration) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bài hát',
      zero: 'Không có bài hát',
    );
    return '$_temp0 · $duration';
  }

  @override
  String get playlistSmartBadge => 'Danh sách phát thông minh';

  @override
  String get playlistTypeBadge => 'Danh sách phát';

  @override
  String get playlistDetailLoadError => 'Không tải được danh sách phát này';

  @override
  String get playlistDetailLoadErrorBody =>
      'Hãy kiểm tra thư mục nhạc có đọc được không, rồi thử lại.';

  @override
  String get playlistDetailNotFound => 'Danh sách phát này không còn ở đây nữa';

  @override
  String get playlistDetailNotFoundBody =>
      'Danh sách đã bị xóa hoặc tệp bộ sưu tập đã thay đổi.';

  @override
  String get playlistDetailEmpty => 'Danh sách phát này trống';

  @override
  String get playlistDetailEmptyBody =>
      'Thêm bài hát từ thư viện để lấp đầy danh sách.';

  @override
  String get playlistDetailEmptySmartBody =>
      'Chưa có bài hát nào khớp với các quy tắc này.';

  @override
  String get playlistDetailAddSongs => 'Thêm bài hát';

  @override
  String get playlistLinkImportTitle => 'Nhập từ liên kết';

  @override
  String get playlistLinkImportBody =>
      'Dán liên kết danh sách phát công khai của Spotify hoặc YouTube Music. Các bài hát đã có trong thư viện sẽ được ghép; phần còn lại bị bỏ qua.';

  @override
  String get playlistLinkUrlLabel => 'Liên kết danh sách phát';

  @override
  String get playlistLinkNameHelper =>
      'Để trống để dùng tên của danh sách phát.';

  @override
  String get playlistLinkUrlRequired => 'Hãy nhập liên kết danh sách phát';

  @override
  String get playlistLinkImportEmpty =>
      'Không có bài hát nào từ liên kết này trong thư viện của bạn';

  @override
  String get playlistLinkDefaultName => 'Danh sách phát đã nhập';

  @override
  String get playlistLinkImportFailed => 'Không nhập được từ liên kết này';

  @override
  String get playlistLinkImporting => 'Đang ghép bài hát…';

  @override
  String get playlistLinkImportAction => 'Nhập';

  @override
  String get playlistBackupImportTitle => 'Nhập bản sao lưu này?';

  @override
  String playlistBackupImportBody(num liked, num playlists) {
    return 'Bản sao lưu có $playlists danh sách phát và $liked mục yêu thích.';
  }

  @override
  String get playlistBackupMerge => 'Hợp nhất';

  @override
  String get playlistBackupReplace => 'Thay thế';

  @override
  String get playlistBackupReplaceTitle =>
      'Thay thế yêu thích và danh sách phát bằng bản sao lưu?';

  @override
  String get playlistBackupReplaceBody =>
      'Thao tác này thay thế mọi bộ sưu tập bằng bản sao lưu. Các tệp nhạc vẫn giữ nguyên.';

  @override
  String get playlistImportFile => 'Nhập danh sách phát hoặc bản sao lưu…';

  @override
  String get playlistImportLink =>
      'Nhập từ liên kết Spotify hoặc YouTube Music…';

  @override
  String get playlistsBackupRestore => 'Sao lưu và khôi phục…';

  @override
  String get playlistImportPickerFailed => 'Không mở được hộp chọn tệp';

  @override
  String get playlistImportStarted => 'Đang nhập…';

  @override
  String get playlistImportUnsupportedFile =>
      'Chọn danh sách phát M3U8 hoặc bản sao lưu ZIP';

  @override
  String get playlistImportFailed => 'Không đọc được tệp đó';

  @override
  String get playlistsLoadError => 'Không tải được danh sách phát của bạn';

  @override
  String get playlistsLoadErrorBody => 'Không đọc được tệp bộ sưu tập.';

  @override
  String get playlistsSelectPrompt => 'Chọn một danh sách phát';

  @override
  String get settingsYtmGroupTitle => 'YouTube Music';

  @override
  String get settingsYtmGroupDescription =>
      'Duyệt, tìm kiếm và phát YouTube Music. Nội dung phát trong hàng đợi và không được thêm vào thư viện; lượt nghe vẫn được ghi vào lịch sử.';

  @override
  String get settingsYtmEnable => 'Bật YouTube Music';

  @override
  String get settingsYtmEnableDescription =>
      'Hiện mục YT Music và cho phép phát YouTube Music. Thay thế Thống kê trên thanh di động; Thống kê vẫn nằm ở đầu trang Thư viện.';

  @override
  String get settingsYtmIosWarningTitle => 'Bật YouTube Music?';

  @override
  String get settingsYtmIosWarningBody =>
      'YouTube Music trong Azurose là tích hợp không chính thức và mặc định bị tắt. Việc sử dụng có thể trái với Điều khoản Dịch vụ của YouTube hoặc ngừng hoạt động bất kỳ lúc nào. Khi bật lên, bạn hoàn toàn tự chịu trách nhiệm về tài khoản và quá trình sử dụng của mình.';

  @override
  String get settingsYtmIosWarningConfirm => 'Tôi hiểu, bật lên';

  @override
  String get settingsYtmAccount => 'Tài khoản';

  @override
  String get settingsYtmAccountDescription =>
      'Quản lý đăng nhập YouTube Music của bạn.';

  @override
  String settingsYtmAccountSignedIn(String account) {
    return 'Đã đăng nhập: $account';
  }

  @override
  String get settingsYtmAccountSignedInGeneric => 'Đã đăng nhập';

  @override
  String get settingsYtmAccountExpired => 'Phiên đăng nhập đã hết hạn';

  @override
  String get settingsYtmAccountSignedOut => 'Chưa đăng nhập';

  @override
  String get settingsYtmSignIn => 'Đăng nhập';

  @override
  String get settingsYtmSignInAgain => 'Đăng nhập lại';

  @override
  String get settingsYtmSignOut => 'Đăng xuất';

  @override
  String get settingsYtmSigningIn => 'Đang đăng nhập…';

  @override
  String get settingsYtmDismissNotice => 'Bỏ qua';

  @override
  String get settingsYtmQuality => 'Chất lượng âm thanh';

  @override
  String get settingsYtmQualityDescription =>
      'Chất lượng phát trực tuyến cho YouTube Music.';

  @override
  String get settingsYtmQualityLow => 'Thấp';

  @override
  String get settingsYtmQualityNormal => 'Thường';

  @override
  String get settingsYtmQualityHigh => 'Cao';

  @override
  String get settingsYtmAutoplayRadio => 'Tự động phát radio khi hết hàng đợi';

  @override
  String get settingsYtmAutoplayRadioDescription =>
      'Khi hàng đợi kết thúc ở một bài YouTube Music, tiếp tục phát các bài tương tự.';

  @override
  String get settingsYtmVideoMaxHeight => 'Độ phân giải video nhạc tối đa';

  @override
  String get settingsYtmVideoMaxHeightDescription =>
      'Độ phân giải video cao nhất dùng cho trình xem video nhạc.';

  @override
  String get settingsYtmVideoHeight480 => '480p';

  @override
  String get settingsYtmVideoHeight720 => '720p';

  @override
  String get settingsYtmVideoHeight1080 => '1080p';

  @override
  String get settingsYtmVideoAutoplay => 'Tự động phát video nhạc';

  @override
  String get settingsYtmVideoAutoplayDescription =>
      'Tự động bắt đầu video nhạc chính thức khi bài YouTube Music có video.';

  @override
  String get settingsYtmDiscordButton => 'Hiện nút YouTube Music trên Discord';

  @override
  String get settingsYtmDiscordButtonDescription =>
      'Thêm nút nghe YouTube Music vào Discord Rich Presence.';

  @override
  String get ytmTitle => 'YouTube Music';

  @override
  String get ytmSearchHint => 'Tìm bài hát, album, nghệ sĩ';

  @override
  String get ytmSearchClear => 'Xóa tìm kiếm';

  @override
  String get ytmReload => 'Tải lại';

  @override
  String get ytmSectionHome => 'Trang chủ';

  @override
  String get ytmSectionExplore => 'Khám phá';

  @override
  String get ytmSectionLibrary => 'Thư viện';

  @override
  String get ytmAccount => 'Tài khoản YouTube Music';

  @override
  String get ytmSignIn => 'Đăng nhập';

  @override
  String get ytmSignInTitle => 'Đăng nhập YouTube Music';

  @override
  String get ytmSignInBanner =>
      'Đăng nhập để có các bản mix, thư viện và bài hát đã thích. Không đăng nhập vẫn có thể duyệt và phát nhạc.';

  @override
  String get ytmReauthBanner =>
      'Phiên đăng nhập YouTube Music đã hết hạn. Hãy đăng nhập lại để giữ thư viện và luồng Premium.';

  @override
  String get ytmDismiss => 'Bỏ qua';

  @override
  String get ytmDisabledTitle => 'YouTube Music đang tắt';

  @override
  String get ytmDisabledBody =>
      'Hãy bật YouTube Music trong Cài đặt → Nguồn trực tuyến để duyệt và phát nhạc.';

  @override
  String get ytmOpenOnlineSources => 'Mở Nguồn trực tuyến';

  @override
  String get ytmLoadMore => 'Tải thêm';

  @override
  String get ytmRetry => 'Thử lại';

  @override
  String get ytmEmptyFeed => 'Chưa có gì để hiển thị ở đây.';

  @override
  String ytmEmptySearch(String query) {
    return 'Không có kết quả cho “$query”.';
  }

  @override
  String get ytmSearchFilterAll => 'Tất cả';

  @override
  String get ytmSearchFilterSongs => 'Bài hát';

  @override
  String get ytmSearchFilterAlbums => 'Album';

  @override
  String get ytmSearchFilterArtists => 'Nghệ sĩ';

  @override
  String get ytmSearchFilterPlaylists => 'Danh sách phát';

  @override
  String get ytmSearching => 'Đang tìm kiếm YouTube Music…';

  @override
  String get ytmLibrarySignedOutTitle => 'Đăng nhập YouTube Music';

  @override
  String get ytmLibrarySignedOutBody =>
      'Đăng nhập để xem bài hát đã thích, danh sách phát, album và nghệ sĩ của bạn.';

  @override
  String get ytmLikedSongs => 'Bài hát đã thích';

  @override
  String get ytmLikedEmpty => 'Chưa có bài hát nào được thích.';

  @override
  String get ytmSavedPlaylists => 'Danh sách phát đã lưu';

  @override
  String get ytmSavedPlaylistsEmpty => 'Chưa lưu danh sách phát nào.';

  @override
  String get ytmSavedAlbums => 'Album đã lưu';

  @override
  String get ytmSavedAlbumsEmpty => 'Chưa lưu album nào.';

  @override
  String get ytmSavedArtists => 'Nghệ sĩ đã lưu';

  @override
  String get ytmSavedArtistsEmpty => 'Chưa lưu nghệ sĩ nào.';

  @override
  String get ytmStartRadio => 'Bắt đầu radio';

  @override
  String get ytmLike => 'Thích';

  @override
  String get ytmUnlike => 'Bỏ thích';

  @override
  String get ytmOpenInYoutubeMusic => 'Mở trong YouTube Music';

  @override
  String ytmTrackSubtitle(String artist, String album) {
    return '$artist · $album';
  }

  @override
  String get ytmTopSongs => 'Bài hát hàng đầu';

  @override
  String get ytmAlbums => 'Album';

  @override
  String get ytmSingles => 'Đĩa đơn & EP';

  @override
  String get ytmSignInDialogTitle => 'Đăng nhập YouTube Music';

  @override
  String get ytmSignInIntro =>
      'Azurose chỉ giữ cookie trên thiết bị này và không bao giờ đưa chúng vào bản sao lưu.';

  @override
  String get ytmSignInWithYoutubeMusic => 'Đăng nhập bằng YouTube Music';

  @override
  String get ytmSignInWebViewHint =>
      'Mở YouTube Music trong trình duyệt tích hợp. Đăng nhập bằng tài khoản Google rồi quay lại đây.';

  @override
  String get ytmImportFromBrowser => 'Nhập từ trình duyệt';

  @override
  String get ytmDetectedBrowsers => 'Trình duyệt trên máy này';

  @override
  String get ytmNoBrowsersDetected =>
      'Không tìm thấy trình duyệt nào. Hãy nhập tệp cookies.txt hoặc dán Cookie header.';

  @override
  String get ytmDetectingBrowsers => 'Đang tìm trình duyệt…';

  @override
  String get ytmImportCookiesFile => 'Nhập cookies.txt';

  @override
  String get ytmPasteCookieHeader => 'Dán Cookie header';

  @override
  String get ytmCookiesFileTitle => 'Nhập cookies.txt';

  @override
  String get ytmCookiesFileLabel => 'Đường dẫn tới cookies.txt';

  @override
  String get ytmCookiesFileHint =>
      'Xuất cookie cho music.youtube.com thành tệp cookies.txt chuẩn Netscape.';

  @override
  String get ytmPasteCookiesTitle => 'Dán Cookie header';

  @override
  String get ytmPasteCookiesBody =>
      'Dán Cookie header sao chép từ music.youtube.com (công cụ dành cho nhà phát triển của trình duyệt), hoặc nội dung của tệp cookies.txt.';

  @override
  String get ytmPasteCookiesPlaceholder => 'SAPISID=…; __Secure-3PAPISID=…';

  @override
  String get ytmImport => 'Nhập';

  @override
  String get ytmClose => 'Đóng';

  @override
  String get ytmSignInFallbacks => 'Hoặc dùng cách đăng nhập khác';

  @override
  String get ytmSignInPrivacyNote =>
      'Thông tin đăng nhập chỉ lưu trên thiết bị này. Không bao giờ nằm trong bản sao lưu hay xuất dữ liệu.';

  @override
  String get ytmCookieImportFailed => 'Không nhập được cookie đó';

  @override
  String get ytmSignOutFailed => 'Không đăng xuất được';

  @override
  String get ytmErrorDisabledTitle => 'YouTube Music không khả dụng';

  @override
  String get ytmErrorDisabledBody =>
      'Bản dựng này không bao gồm hỗ trợ YouTube Music.';

  @override
  String get ytmErrorNotSignedInTitle => 'Đăng nhập YouTube Music';

  @override
  String get ytmErrorNotSignedInBody =>
      'Đăng nhập để dùng thư viện YouTube Music, bài hát đã thích và danh sách phát.';

  @override
  String get ytmErrorAuthExpiredTitle =>
      'Phiên đăng nhập YouTube Music đã hết hạn';

  @override
  String get ytmErrorAuthExpiredBody =>
      'Đăng nhập lại để giữ thư viện và luồng Premium.';

  @override
  String get ytmErrorOfflineTitle => 'Không kết nối được YouTube Music';

  @override
  String get ytmErrorOfflineBody => 'Hãy kiểm tra kết nối mạng và thử lại.';

  @override
  String get ytmErrorUnsupportedTitle => 'Không khả dụng trên thiết bị này';

  @override
  String get ytmErrorUnsupportedBody =>
      'Hành động này không được hỗ trợ cho YouTube Music tại đây.';

  @override
  String get ytmErrorGenericTitle => 'Không tải được YouTube Music';

  @override
  String get ytmErrorGenericBody => 'Đã xảy ra lỗi. Hãy thử lại.';

  @override
  String get ytmActionFailed => 'Không thực hiện được. Hãy thử lại.';

  @override
  String get playerVideoModeCover => 'Ảnh bìa';

  @override
  String get playerVideoModeVideo => 'Video';

  @override
  String get playerVideoLoading => 'Đang tải video…';

  @override
  String get playerVideoUnavailable => 'Bài này không có video nhạc';

  @override
  String get playerVideoHidePanel => 'Ẩn lời & danh sách phát (T)';

  @override
  String get playerVideoShowPanel => 'Hiện lời & danh sách phát (T)';

  @override
  String get playerVideoPanelHint =>
      'Mẹo: nhấp đúp vào video hoặc nhấn T để ẩn lời & danh sách phát';

  @override
  String get ytmCloseDialog => 'Đóng hộp thoại đăng nhập';

  @override
  String librarySortBy(String field) {
    return 'Sắp xếp: $field';
  }

  @override
  String playlistsCounts(int custom, int smart) {
    return '$custom tùy chỉnh · $smart thông minh';
  }

  @override
  String get noticeScanFailed => 'Quét thư viện thất bại';

  @override
  String get noticeScanInProgress => 'Đang có tiến trình quét chạy';

  @override
  String get noticeLibraryError => 'Lỗi thư viện';

  @override
  String noticeReplayGainFinished(int tagged) {
    return 'Hoàn tất ReplayGain · đã gắn $tagged bài';
  }

  @override
  String get noticeReplayGainUpToDate =>
      'Hoàn tất ReplayGain · tất cả bài hát đã cập nhật';

  @override
  String get noticeReplayGainCancelled => 'Đã hủy ReplayGain';

  @override
  String noticeReplayGainCancelledPartial(int tagged) {
    return 'Đã hủy ReplayGain · giữ $tagged bài đã gắn';
  }

  @override
  String get noticeReplayGainFailed => 'Quét ReplayGain thất bại';

  @override
  String get noticeReplayGainNotAvailable =>
      'Bản dựng này không có trình quét ReplayGain';

  @override
  String get noticeReplayGainEmpty => 'Không có bài hát nào để quét ReplayGain';

  @override
  String get noticeReplayGainAlbumNotFound =>
      'Không tìm thấy album để quét ReplayGain';

  @override
  String get noticeLyricsNotSaved => 'Không lưu được lời bài hát';

  @override
  String noticeLyricsBatchFinished(int saved) {
    return 'Hoàn tất tải lời hàng loạt · đã lưu $saved bài';
  }

  @override
  String get noticeLyricsBatchCancelled => 'Đã hủy tải lời hàng loạt';

  @override
  String get noticeCoverSet => 'Đã cập nhật ảnh bìa';

  @override
  String get noticeCoverFailed => 'Không cập nhật được ảnh bìa';

  @override
  String get noticeArtistPictureSet => 'Đã cập nhật ảnh nghệ sĩ';

  @override
  String get noticeArtistPictureReset => 'Đã đặt lại ảnh nghệ sĩ';

  @override
  String get noticeArtistPictureRefreshed => 'Đã làm mới ảnh nghệ sĩ';

  @override
  String get noticeArtistPictureNotFound => 'Không tìm thấy ảnh nghệ sĩ';

  @override
  String get noticeArtistPictureFailed => 'Không cập nhật được ảnh nghệ sĩ';

  @override
  String get noticeArtistPicturesCleared => 'Đã xóa bộ nhớ đệm ảnh nghệ sĩ';

  @override
  String get noticeBackupExported => 'Đã xuất bản sao lưu';

  @override
  String get noticePlaylistExported => 'Đã xuất danh sách phát';

  @override
  String get noticeExportFailed => 'Xuất dữ liệu thất bại';

  @override
  String get noticeBackupImported => 'Đã nhập bản sao lưu';

  @override
  String noticePlaylistImported(String name) {
    return 'Đã nhập “$name”';
  }

  @override
  String get noticePlaylistImportedGeneric => 'Đã nhập danh sách phát';

  @override
  String get noticeImportFailed => 'Nhập dữ liệu thất bại';

  @override
  String get noticeImportEmpty => 'Không có dữ liệu hợp lệ để nhập từ tệp này';

  @override
  String get noticeImportInProgress => 'Đang có tiến trình nhập khác đang chạy';

  @override
  String noticeOutputDeviceLost(String device) {
    return 'Thiết bị đầu ra “$device” đã ngắt kết nối';
  }

  @override
  String get noticeOutputDeviceLostGeneric =>
      'Thiết bị đầu ra âm thanh đã ngắt kết nối';

  @override
  String get noticeOutputSwitchFailed =>
      'Không chuyển được thiết bị đầu ra âm thanh';

  @override
  String get noticeAudioEngineFailed => 'Lỗi bộ xử lý âm thanh';

  @override
  String get noticeCrossfadeFailed => 'Không áp dụng được chuyển tiếp mượt';

  @override
  String get noticeDirectVolumeLocked =>
      'Âm lượng do DAC điều khiển ở chế độ bit-perfect';

  @override
  String noticeListensImported(int added) {
    return 'Đã nhập $added lượt nghe';
  }

  @override
  String noticeListensExported(int count) {
    return 'Đã xuất $count lượt nghe';
  }

  @override
  String get noticeListensImportFailed => 'Không nhập được lịch sử nghe';
}
