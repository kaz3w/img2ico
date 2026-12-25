use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Parser;
use image::imageops::FilterType;
use image::{DynamicImage, ImageEncoder, RgbaImage};

/// PNG / JPEG から Windows の .ico ファイルを作成するツール
#[derive(Parser, Debug)]
#[command(name = "png2ico", version, about)]
struct Args {
    /// 入力する画像ファイル、またはフォルダ(.png / .jpg / .jpeg)。
    /// ファイルを複数指定した場合は全画像を1つの .ico にまとめる。
    /// フォルダを指定した場合、または --output-dir を指定した場合は、
    /// 各ファイルを個別の .ico に変換する。
    #[arg(required = true)]
    inputs: Vec<PathBuf>,

    /// 出力する .ico ファイル(省略時は最初の入力ファイル名の .ico)
    /// --output-dir とは同時に指定できない
    #[arg(short, long, conflicts_with = "output_dir")]
    output: Option<PathBuf>,

    /// 出力先のフォルダ。指定すると各入力を個別の .ico に変換してこの
    /// フォルダに書き出す(存在しなければ作成する)
    #[arg(short = 'd', long)]
    output_dir: Option<PathBuf>,

    /// 入力にフォルダを指定したとき、サブフォルダも再帰的に探索する
    #[arg(short, long)]
    recursive: bool,

    /// 生成するサイズのカンマ区切りリスト(例: 16,32,48,256)。
    /// 指定すると各サイズにリサイズして1枚の .ico に格納する。
    /// 省略時は入力画像のサイズをそのまま使う。
    #[arg(short, long, value_delimiter = ',', value_parser = parse_size)]
    sizes: Vec<u32>,

    /// PNG ではなく BMP(BGRA + AND マスク)形式で格納する。
    /// 古い Windows でも扱えるが、256x256 は作れない。
    #[arg(long)]
    bmp: bool,
}

fn parse_size(s: &str) -> Result<u32, String> {
    let v: u32 = s.trim().parse().map_err(|_| format!("不正なサイズ: {s}"))?;
    if !(1..=256).contains(&v) {
        return Err(format!("サイズは 1〜256 の範囲で指定してください: {v}"));
    }
    Ok(v)
}

/// 1 エントリ分の画像データ(PNG または BMP)を作る
struct IcoImage {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

fn encode_png(img: &RgbaImage) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut buf);
    encoder
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ColorType::Rgba8.into(),
        )
        .context("PNG エンコードに失敗しました")?;
    Ok(buf)
}

/// ICO 内の BMP 形式: BITMAPINFOHEADER(高さは2倍) + BGRA(下から上) + AND マスク
fn encode_bmp(img: &RgbaImage) -> Result<Vec<u8>> {
    let (w, h) = (img.width(), img.height());
    if w > 256 || h > 256 {
        bail!("BMP 形式で格納できるのは 256x256 までです: {w}x{h}");
    }
    let mut out = Vec::with_capacity(40 + (w * h * 4) as usize + (h * (w.div_ceil(32) * 4)) as usize);

    // BITMAPINFOHEADER
    out.extend_from_slice(&40u32.to_le_bytes()); // biSize
    out.extend_from_slice(&w.to_le_bytes()); // biWidth
    out.extend_from_slice(&(h * 2).to_le_bytes()); // biHeight: 画像+ANDマスクの合計
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // biCompression: BI_RGB
    out.extend_from_slice(&0u32.to_le_bytes()); // biSizeImage(0 でも可)
    out.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    out.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

    // ピクセルデータ: 下段から、B,G,R,A の順
    for y in (0..h).rev() {
        for x in 0..w {
            let px = img.get_pixel(x, y).0;
            out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
        }
    }

    // AND マスク: 1行あたり 32bit 単位で 0 埋め(アルファは BI_RGB 32bit で伝わる)
    let mask_row = w.div_ceil(32) * 4;
    out.extend_from_slice(&vec![0u8; (mask_row * h) as usize]);
    Ok(out)
}

fn make_image(img: &DynamicImage, size: u32, as_bmp: bool) -> Result<IcoImage> {
    let rgba = img.to_rgba8();
    let resized = if rgba.width() == size && rgba.height() == size {
        rgba
    } else {
        image::imageops::resize(&rgba, size, size, FilterType::Lanczos3)
    };
    if as_bmp {
        Ok(IcoImage {
            width: size,
            height: size,
            data: encode_bmp(&resized)?,
        })
    } else {
        Ok(IcoImage {
            width: size,
            height: size,
            data: encode_png(&resized)?,
        })
    }
}

/// ICO ファイル本体を組み立てる
fn build_ico(images: &[IcoImage]) -> Result<Vec<u8>> {
    if images.is_empty() {
        bail!("格納する画像がありません");
    }
    if images.len() > 65535 {
        bail!("エントリ数が多すぎます(最大 65535)");
    }

    let header_size = 6 + 16 * images.len();
    let mut offsets = Vec::with_capacity(images.len());
    let mut pos = header_size;
    for im in images {
        offsets.push(pos);
        pos += im.data.len();
    }

    let mut out = Vec::with_capacity(pos);
    // ICONDIR
    out.extend_from_slice(&0u16.to_le_bytes()); // 予約
    out.extend_from_slice(&1u16.to_le_bytes()); // 種類: 1 = アイコン
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());

    // ICONDIRENTRY
    for (im, off) in images.iter().zip(offsets.iter()) {
        let w: u8 = if im.width >= 256 { 0 } else { im.width as u8 };
        let h: u8 = if im.height >= 256 { 0 } else { im.height as u8 };
        out.push(w);
        out.push(h);
        out.push(0); // 色数(0 = 256以上)
        out.push(0); // 予約
        out.extend_from_slice(&1u16.to_le_bytes()); // 平面数
        out.extend_from_slice(&32u16.to_le_bytes()); // ビット深度
        out.extend_from_slice(&(im.data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(*off as u32).to_le_bytes());
    }

    for im in images {
        out.extend_from_slice(&im.data);
    }
    Ok(out)
}

/// 入力画像から格納サイズを決める。
/// --sizes があればそれを、なければ画像自身のサイズを使う。
fn sizes_for(img: &DynamicImage, requested: &[u32], as_bmp: bool) -> Vec<u32> {
    if !requested.is_empty() {
        return requested.to_vec();
    }
    let (w, h) = (img.width(), img.height());
    if as_bmp && (w > 256 || h > 256) {
        // BMP 形式の上限に合わせて縮小
        return vec![256];
    }
    vec![w.clamp(1, 256)]
}

fn is_supported(path: &Path) -> bool {
    path.extension().map(|e| {
        let e = e.to_string_lossy().to_ascii_lowercase();
        matches!(e.as_str(), "png" | "jpg" | "jpeg")
    }) == Some(true)
}

/// フォルダ内の対応画像を列挙する(名前順)。recursive ならサブフォルダも辿る。
fn collect_dir(dir: &Path, recursive: bool) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let entries = fs::read_dir(&d)
            .with_context(|| format!("フォルダを読み取れません: {}", d.display()))?;
        for entry in entries {
            let entry = entry.with_context(|| format!("読み取りに失敗: {}", d.display()))?;
            let path = entry.path();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                if recursive {
                    stack.push(path);
                }
            } else if is_supported(&path) {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// 1 ファイルを変換して .ico を書き出す。成否を返す。
fn convert_one(input: &Path, output: &Path, args: &Args) -> Result<()> {
    let img = image::open(input)
        .with_context(|| format!("読み込みに失敗しました: {}", input.display()))?;
    let mut images: Vec<IcoImage> = Vec::new();
    for size in sizes_for(&img, &args.sizes, args.bmp) {
        images.push(make_image(&img, size, args.bmp)?);
    }
    images.sort_by_key(|a| std::cmp::Reverse(a.width.max(a.height)));

    let ico = build_ico(&images)?;
    fs::write(output, &ico)
        .with_context(|| format!("書き出しに失敗しました: {}", output.display()))?;

    let sizes: Vec<String> = images
        .iter()
        .map(|i| format!("{}x{}", i.width, i.height))
        .collect();
    println!(
        "{} -> {}({} エントリ: {})",
        input.display(),
        output.display(),
        images.len(),
        sizes.join(", "),
    );
    Ok(())
}

/// 各ファイルを個別の .ico に変換する(フォルダ入力・--output-dir 指定時)。
fn run_batch(files: &[PathBuf], args: &Args) -> Result<()> {
    let out_dir = args.output_dir.as_deref();
    if let Some(dir) = out_dir {
        fs::create_dir_all(dir)
            .with_context(|| format!("出力フォルダを作成できません: {}", dir.display()))?;
    }

    let mut ok = 0usize;
    let mut failed = 0usize;
    for file in files {
        let stem = file
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "icon".to_string());
        let output = match out_dir {
            Some(dir) => dir.join(format!("{stem}.ico")),
            // --output-dir なしなら入力ファイルと同じ場所に出す
            None => file.with_extension("ico"),
        };
        if let Err(e) = convert_one(file, &output, args) {
            eprintln!("エラー: {e:#}");
            failed += 1;
        } else {
            ok += 1;
        }
    }
    println!("完了:{ok} 件変換、{failed} 件失敗");
    if failed > 0 {
        bail!("{} 件の変換に失敗しました", failed);
    }
    Ok(())
}

fn run(args: &Args) -> Result<()> {
    // 入力を展開する:フォルダは中身の画像に、ファイルはそのまま
    let mut files: Vec<PathBuf> = Vec::new();
    let mut batch = args.output_dir.is_some();
    for input in &args.inputs {
        if input.is_dir() {
            batch = true;
            let found = collect_dir(input, args.recursive)
                .with_context(|| format!("フォルダを処理できません: {}", input.display()))?;
            if found.is_empty() {
                eprintln!(
                    "警告:{} に対応する画像(.png / .jpg / .jpeg)が見つかりませんでした",
                    input.display()
                );
            }
            files.extend(found);
        } else if !input.exists() {
            bail!("ファイルまたはフォルダが見つかりません: {}", input.display());
        } else if !is_supported(input) {
            bail!(
                "対応している拡張子は .png / .jpg / .jpeg です: {}",
                input.display()
            );
        } else {
            files.push(input.clone());
        }
    }

    if files.is_empty() {
        bail!("変換対象の画像がありません");
    }

    if batch {
        return run_batch(&files, args);
    }

    // 従来動作:複数ファイルを 1 つの .ico にまとめる
    let mut images: Vec<IcoImage> = Vec::new();
    for input in &files {
        let img = image::open(input)
            .with_context(|| format!("読み込みに失敗しました: {}", input.display()))?;
        for size in sizes_for(&img, &args.sizes, args.bmp) {
            images.push(make_image(&img, size, args.bmp)?);
        }
    }

    // ICO は先頭の大きいサイズを既定として使うため、大きい順に並べる
    images.sort_by_key(|a| std::cmp::Reverse(a.width.max(a.height)));

    let output = args.output.clone().unwrap_or_else(|| {
        let stem = files[0]
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "icon".to_string());
        Path::new(&stem).with_extension("ico").to_path_buf()
    });

    let ico = build_ico(&images)?;
    fs::write(&output, &ico)
        .with_context(|| format!("書き出しに失敗しました: {}", output.display()))?;

    let sizes: Vec<String> = images
        .iter()
        .map(|i| format!("{}x{}", i.width, i.height))
        .collect();
    println!(
        "{} を作成しました({} エントリ: {}, {})",
        output.display(),
        images.len(),
        sizes.join(", "),
        if args.bmp { "BMP 形式" } else { "PNG 形式" }
    );
    Ok(())
}

fn main() {
    let args = Args::parse();
    if let Err(e) = run(&args) {
        eprintln!("エラー: {e:#}");
        std::process::exit(1);
    }
}
