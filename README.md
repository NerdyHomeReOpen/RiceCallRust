# RiceCall Rust

RiceCall 桌面 App 的試作版：整個畫面都用 Rust 畫，不含瀏覽器核心。目前只有畫面和假資料，不會連線到任何服務。

## 執行

```sh
cargo run --release
```

需要 Rust 1.92 以上。Linux 還需要 `libxkbcommon` 與 OpenGL。

其他指令：

| 指令 | 用途 |
| --- | --- |
| `cargo test` | 單元測試 |
| `cargo run -- --shots <資料夾> [場景…]` | 不開視窗，把畫面存成 PNG；場景後面可以接動作，例如 `server@menu:80:233,wait:0.2` |
| `cargo run --example sheet -- <out.png> <欄數> <圖…>` | 把多張截圖併成一張方便比較 |
| `python3 tools/convert_assets.py <App 的 public/>` | 把原始碼用到的圖轉成 `assets/img` |

## 程式怎麼分

| 位置 | 內容 |
| --- | --- |
| `src/data/` | 資料型別、`Store` 和假資料。換成真的連線時只改這裡 |
| `src/views/` | 主視窗的畫面；每個畫面是「狀態 → 元素樹」的函式 |
| `src/popups/` | 彈窗，每一種是一個獨立的系統視窗 |
| `src/dom/` | 很薄的排版層：元素樹、Tailwind 樣式名稱、Flexbox、捲軸、滑鼠與輸入框 |
| `src/app.rs` | 開了哪些視窗、每一格的流程 |

`src/dom/` 讓畫面可以沿用 App 裡同一串 Tailwind class，所以尺寸、間距和顏色能直接對照。它不是瀏覽器：只認得用到的 class，遇到不認得的會在終端機印出來。

## 為什麼選 egui

需求是多視窗、無邊框自訂標題列、中文顯示與輸入法、圖片與拼圖背景、三個平台，以及和 MIT 相容的授權。

| 框架 | 結果 |
| --- | --- |
| **egui / eframe 0.38** | 選用。MIT 或 Apache-2.0；多個原生視窗、無邊框、系統字型、輸入法、直接用座標畫圖塊 |
| iced 0.14 | 多視窗可用，但自訂繪製與輸入法的更新較慢 |
| Slint 1.19 | 授權是 GPL、免費但有條件，或付費，不適合 MIT 專案 |
| GPUI 0.3 | 主要為 Zed 開發，文件少 |

## 用到的套件與授權

| 套件 | 用途 | 授權 |
| --- | --- | --- |
| eframe / egui | 視窗、繪圖、輸入 | MIT 或 Apache-2.0 |
| taffy | Flexbox 排版 | MIT |
| fontique、skrifa | 找系統字型 | MIT 或 Apache-2.0 |
| image | 讀 PNG、JPEG、WebP、GIF | MIT 或 Apache-2.0 |
| pulldown-cmark | 解析 Markdown | MIT |
| rfd | 系統的選檔、存檔視窗 | MIT |
| serde_json | 讀語言檔 | MIT 或 Apache-2.0 |

圖片與文字來自 RiceCall App 和 RiceCallStaticJson。`assets/img/icon` 的符號是 Font Awesome 5 Free（CC BY 4.0），用 `tools/convert_icons.py` 從 App 的 react-icons 轉出。
