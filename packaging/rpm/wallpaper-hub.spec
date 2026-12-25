%global debug_package %{nil}
%undefine _enable_debug_packages

Name:           wallpaper-hub
Version:        %{_version}
Release:        1
Summary:        Native Wallpaper Engine scene wallpaper engine for Wayland
License:        LicenseRef-MIT-NC AND LGPL-2.1-or-later
URL:            https://github.com/Sunrise-Valley/wallpaper-hub
Source0:        wallpaper-hub-%{_version}-files.tar.gz
BuildArch:      x86_64
AutoReqProv:    yes

Requires: python3
# Loaded with dlopen / private FFmpeg transitive deps; sonames resolve to
# libva / libdrm / libglvnd-egl / vulkan-loader / wayland / xkbcommon packages.
Requires: libva.so.2()(64bit)
Requires: libdrm.so.2()(64bit)
Requires: libwayland-client.so.0()(64bit)
Requires: libxkbcommon.so.0()(64bit)
Requires: libEGL.so.1()(64bit)
Requires: libvulkan.so.1()(64bit)

%description
Wallpaper Hub plays Wallpaper Engine "scene" wallpapers natively on Wayland:
it parses scene.pkg, renders the scene with its own EGL/GLES renderer and puts
it on the wlr-layer-shell background layer, one surface per output. No Wine,
Electron, WebView or CEF.

Wallpaper Engine program files and original built-in asset dumps are not bundled
or read. The package ships MIT-NC compatibility assets under
/usr/share/wallpaper-hub/assets-fallback (textures are reference-guided restyled
reconstructions; raw reference files are not bundled) so scenes render out of the
box; resources inside scene.pkg take precedence.

A private FFmpeg 8.0.1 runtime (LGPL-2.1-or-later) is bundled under
/usr/lib/wallpaper-hub (shared libraries plus ffmpeg/ffprobe); system ffmpeg/libav
packages are not required. The package ships we-native (layer-shell kernel),
wallpaper-hub (COSMIC front-end) and we-ctl (CLI), with systemd user units.

%prep
# Source0 is a pre-staged file tree tarball extracted in %install.

%build
# No compilation: binaries are built in the Ubuntu 24.04 baseline environment.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}
tar -C %{buildroot} -xzf %{SOURCE0}

%files
/usr/bin/we-native
/usr/bin/wallpaper-hub
/usr/bin/we-ctl
/usr/lib/wallpaper-hub
/usr/share/wallpaper-hub
/usr/lib/systemd/user/wallpaper-hub.service
/usr/lib/systemd/user/wallpaper-native-kernel.service
/usr/share/applications/io.github.sunrise_valley.wallpaper_hub.desktop
/usr/share/applications/wallpaper-hub-kernel.desktop
/usr/share/metainfo/io.github.sunrise_valley.wallpaper_hub.metainfo.xml
/usr/share/icons/hicolor/scalable/apps/io.github.sunrise_valley.wallpaper_hub.svg
/usr/share/man/man1/wallpaper-hub.1*
/usr/share/man/man1/we-native.1*
/usr/share/man/man1/we-ctl.1*
/usr/share/doc/wallpaper-hub

%changelog
* Sun Dec 20 2026 Sunrise-Valley <sunrise-valley@users.noreply.github.com> - %{_version}-1
- Release %{_version}
