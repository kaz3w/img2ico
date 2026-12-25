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

# フォルダ内の一括変換(各画像を個別の .ico にして --output-dir に出す)
png2ico ./icons -d ./ico_out --sizes 16,32,48,256

# --output-dir なしなら入力と同じ場所に .ico を作る
png2ico ./icons --sizes 32

# サブフォルダも再帰的に探索する
png2ico ./icons -d ./ico_out -r

# 古い Windows 向けに BMP(BGRA + AND マスク)形式で格納する
png2ico icon.png -o legacy.ico --sizes 16,32,48 --bmp
```

## オプション

| オプション | 説明 |
| --- | --- |
| 入力 | `.png` / `.jpg` / `.jpeg` に対応。ファイルを複数指定すると全部を 1 つの `.ico` にまとめる。フォルダを指定すると各ファイルを個別の `.ico` に変換する |
| `-o, --output <PATH>` | 出力先。省略時は最初の入力ファイル名の `.ico`(`--output-dir` と排他) |
| `-d, --output-dir <DIR>` | 出力先のフォルダ。指定すると各入力を個別の `.ico` に変換して書き出す(存在しなければ作成) |
| `-r, --recursive` | 入力フォルダのサブフォルダも再帰的に探索する |
| `-s, --sizes <16,32,...>` | リサイズして格納するサイズ(1〜256、カンマ区切り)。省略時は入力サイズのまま |
| `--bmp` | PNG ではなく BMP 形式で格納(256x256 は不可) |

## ICO 形式についてのメモ

- 256x256 のエントリは PNG 格納が事実上の標準です(`--bmp` では 256 を作れません)。
- エントリの幅・高さが 256 のときはヘッダに 0 として記録します(仕様上の表現)。
- Windows は既定で最も大きいエントリを使い、タスクバーなどでは小さいサイズを選びます。
  `--sizes 16,24,32,48,256` 指定が実務上よくある構成です。
