"""Package the cross-compiled Linux executables without executing either one."""
from pathlib import Path
import tarfile
import sys

root = Path(__file__).resolve().parents[2]
profile = sys.argv[1] if len(sys.argv)>1 else 'release'
if profile not in ('release','debug'):
    raise ValueError('expected debug or release')
build = root / 'target/x86_64-unknown-linux-gnu' / profile
out = root / 'dist'
out.mkdir(exist_ok=True)
with tarfile.open(out / f'Veyra-linux-x86_64-{profile}.tar.gz', 'w:gz') as archive:
    for source, dest, mode in [
        (build/'veyra','usr/bin/veyra',0o755),
        (build/'veyra-awg','usr/libexec/veyra-awg',0o755),
        (build/'veyra-helper','usr/libexec/veyra-helper',0o755),
        (root/'assets/veyra.png','usr/share/icons/hicolor/256x256/apps/veyra.png',0o644),
        (root/'packaging/linux/veyra.desktop','usr/share/applications/veyra.desktop',0o644),
        *[(root/src,'usr/share/doc/veyra/'+dest,0o644) for src,dest in [
          ('README.md','README.md'),('PLATFORM_SUPPORT.md','PLATFORM_SUPPORT.md'),('LICENSE','LICENSE'),
          ('vendor/amneziawg-go/LICENSE','AmneziaWG.txt'),('vendor/rynet/LICENSE','ryNet.txt'),
          ('assets/icons/LICENSE','Lucide.txt'),('assets/fonts/onest/OFL.txt','OFL.txt'),
          ('assets/map/SOURCE.md','NaturalEarth.md'),('THIRD_PARTY_NOTICES','THIRD_PARTY_NOTICES')]]
    ]:
        info=archive.gettarinfo(str(source),arcname=dest)
        info.uid=info.gid=0
        info.uname=info.gname='root'
        info.mode=mode
        with source.open('rb') as binary:
            archive.addfile(info,binary)
