%global debug_package %{nil}

Name:           azurose
Version:        @VERSION@
Release:        1%{?dist}
Summary:        Native, bit-perfect music player for Linux

License:        EUPL-1.2
URL:            https://github.com/Okarin2507/azurose

Requires:       (mpv-libs or libmpv2)
Requires:       (alsa-lib or libasound2)
Recommends:     yt-dlp
Recommends:     rsgain

%description
Azurose is a native Linux music player featuring gapless and Direct ALSA
bit-perfect playback on libmpv and PipeWire, a 32-band parametric equalizer,
synced lyrics, local listening statistics and recaps, optional YouTube Music
streaming, and a Material 3 Expressive GPU-accelerated interface.

%install
install -D -m 755 "%{_sourcedir}/azurose" "%{buildroot}%{_bindir}/azurose"
install -D -m 644 "%{_sourcedir}/azurose.desktop" "%{buildroot}%{_datadir}/applications/azurose.desktop"
mkdir -p "%{buildroot}%{_datadir}/icons"
cp -a "%{_sourcedir}/hicolor" "%{buildroot}%{_datadir}/icons/hicolor"
install -D -m 644 "%{_sourcedir}/LICENSE" "%{buildroot}%{_datadir}/licenses/azurose/LICENSE"
install -D -m 644 "%{_sourcedir}/NOTICE.md" "%{buildroot}%{_datadir}/licenses/azurose/NOTICE.md"
install -D -m 644 "%{_sourcedir}/Roboto-OFL.txt" "%{buildroot}%{_datadir}/licenses/azurose/Roboto-OFL.txt"

%post
update-desktop-database %{_datadir}/applications >/dev/null 2>&1 || :
gtk-update-icon-cache -q -t %{_datadir}/icons/hicolor >/dev/null 2>&1 || :

%postun
update-desktop-database %{_datadir}/applications >/dev/null 2>&1 || :
gtk-update-icon-cache -q -t %{_datadir}/icons/hicolor >/dev/null 2>&1 || :

%files
%{_bindir}/azurose
%{_datadir}/applications/azurose.desktop
%{_datadir}/icons/hicolor/*/apps/azurose*
%license %{_datadir}/licenses/azurose/LICENSE
%license %{_datadir}/licenses/azurose/NOTICE.md
%license %{_datadir}/licenses/azurose/Roboto-OFL.txt
