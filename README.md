# png2ico

PNG / JPEG ファイルから Windows の `.ico` ファイルを作成するコマンドラインツールです。
ICO の格納形式は PNG(デフォルト)と BMP(`--bmp`)の両方に対応しています。

## ビルド

```sh
cargo build --release
# => target/release/png2ico
```

## 使い方

```sh
# 入力画像をそのまま 1 エントリの .ico に(出力名省略時は test_icon.ico ができる)
png2ico icon.png

# JPEG も入力できます(透過はないので背景不透明のまま変換される)
png2ico photo.jpg -o app.ico --sizes 16,32,48,256

# よく使うサイズ一式を 1 つの .ico にまとめる
png2ico icon.png -o app.ico --sizes 16,32,48,256

# 複数の画像を 1 つの .ico にまとめる(大きい順に並ぶ・PNG と JPEG の混在も可)
png2ico small.png large.jpg -o app.ico

# 古い Windows 向けに BMP(BGRA + AND マスク)形式で格納する
png2ico icon.png -o legacy.ico --sizes 16,32,48 --bmp
```

## オプション

| オプション | 説明 |
| --- | --- |
| 入力 | `.png` / `.jpg` / `.jpeg` に対応。複数指定すると全部を 1 つの `.ico` にまとめる |
| `-o, --output <PATH>` | 出力先。省略時は最初の入力ファイル名の `.ico` |
| `-s, --sizes <16,32,...>` | リサイズして格納するサイズ(1〜256、カンマ区切り)。省略時は入力サイズのまま |
| `--bmp` | PNG ではなく BMP 形式で格納(256x256 は不可) |

## ICO 形式についてのメモ

- 256x256 のエントリは PNG 格納が事実上の標準です(`--bmp` では 256 を作れません)。
- エントリの幅・高さが 256 のときはヘッダに 0 として記録します(仕様上の表現)。
- Windows は既定で最も大きいエントリを使い、タスクバーなどでは小さいサイズを選びます。
  `--sizes 16,24,32,48,256` 指定が実務上よくある構成です。
