"""Only the reviewed Xiao Bai / Xiao Hei artwork can enter a build or benchmark."""
import hashlib
from pathlib import Path

PORTRAITS = {
    'frontend/assets/portraits/bai-angry.png': 'abdf578e460a5e362123c60f4320766d20984cd0b01c02e5cf35e8f9af2539b7',
    'frontend/assets/portraits/bai-happy.png': 'ab80f9455d2a0eb54fca89d565cb684c81c7b806845a2354ed8f0c67e4445595',
    'frontend/assets/portraits/bai-normal.png': '434768628e17cafe72d195795201b41630845d89dbe393765f2a4f28aa6059e5',
    'frontend/assets/portraits/bai-relieved.png': 'b7aa7bac92c50c774a1d678dadee57019ab7ca1056ef3620883661e0f3570ca2',
    'frontend/assets/portraits/bai-scared.png': '837de3e1a03c01bbb1c9105c90c51dd268b4b55e7aab683cda05c1b3ef38cb0f',
    'frontend/assets/portraits/bai-think.png': '67a84215a3b0b989b4aad23162ceb9be09ad01889f9a1e1a5df7c5ef4d096bfe',
    'frontend/assets/portraits/hei-angry.png': '97d62c0b708cd2f5e926db5d57d285b2025b2ae22af6f70cebb5d900ab5dbc92',
    'frontend/assets/portraits/hei-cold.png': '6a44994dbb8aa8fbf3e695bab1b14e4acb93461aef6a0c073c1c920251eab54b',
    'frontend/assets/portraits/hei-happy.png': 'ad96d94430b443c5b5e2fee4e72a036bd6a814086c3c7a351ae681b48e1c8bc3',
    'frontend/assets/portraits/hei-normal.png': 'a68eb326548425e5f0c415e3f96caa050a85f76b474149604de82d0f41e35012',
    'frontend/assets/portraits/hei-scared.png': '84a22bef129e76f1cfb07048706a5d3a850fbc258022efbcc5701af893d46a6d',
    'frontend/assets/portraits/hei-think.png': '424e979d98821dd47a0a19c92ca107bae4e2ae757a2ac9901ad86a5ba0ed55ef',
}
# Git object IDs identify retired artwork even after a rename. No image is stored here.
RETIRED = {
    '17b573130559b2247f63b125b5a9cfe9d58aa93c',
    '490106270c225df0d8676c2d30b307cb8f7f2943',
    '4beb37a5a4aac83a0f08ff01a8e976a1423aa4ae',
    'a53501018b82a12dc32d7601bf273526a720c20d',
    'daefed969b6e32c6404e7184800fc8860b3f2562',
    'e8d298069d8858fb77401171d1872cf4a0813a70',
    'eb42ce9b90b07b1899b38b2d629d8f65c486ff9f',
    'ff3b2e3eaca40b5496403c0c0c52470446a3fc70',
}


def verify(root):
    root = Path(root).resolve()
    folder = root/'frontend/assets/portraits'
    items = {p.relative_to(root).as_posix() for p in folder.iterdir()}
    if items != set(PORTRAITS) or folder.resolve() != folder:
        raise SystemExit('内置立绘清单不符：只允许小白和小黑的十二张标准差分')
    for name, digest in PORTRAITS.items():
        file = root/name
        if file.resolve() != file or not file.is_file() or hashlib.sha256(file.read_bytes()).hexdigest() != digest:
            raise SystemExit('内置立绘文件与已核对版本不符：'+name)
    for file in (root/'frontend').rglob('*'):
        if file.is_symlink():
            raise SystemExit('前端打包目录不可包含符号链接：'+file.name)
        if not file.is_file():
            continue
        # PNG content, not the extension, determines what must be checked.
        with file.open('rb') as stream:
            if stream.read(8) != b'\x89PNG\r\n\x1a\n':
                continue
        data = file.read_bytes()
        if hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest() in RETIRED:
            raise SystemExit('发现退役图片，停止构建：'+file.name)
    print('PASS Xiao Bai / Xiao Hei: 12 approved portraits, names and SHA-256 verified; no retired originals in frontend')


if __name__ == '__main__':
    verify(Path(__file__).resolve().parents[1])
