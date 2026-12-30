# RiceCall Rust

**這是試作，還不能連到正式的 RiceCall。** 要使用 RiceCall，請下載[正式的 RiceCall App](https://github.com/NerdyHomeReOpen/RiceCall)。

RiceCall 桌面 App 的試作版：整個畫面都用 Rust 畫，不含瀏覽器核心。預設用寫死的假資料，不連線；加上 `--server` 才會登入這台電腦上的 Main Service。做到哪裡看 [PROGRESS.md](PROGRESS.md)。

## 執行

```sh
cargo run --release                 # 假資料
cargo run --release -- --server     # 登入 http://localhost:4500 的 Main Service
```

`--server` 後面可以接別的網址，但只接受這台電腦（`localhost`、`127.0.0.1`）。`https` 網址會走加密連線，憑證由系統檢查。

怎麼得到 Windows 版，看 [docs/windows.md](docs/windows.md)。

需要 Rust 1.92 以上和 C++ 編譯器（macOS 是 Xcode，Windows 是 Visual Studio）。Linux 還需要 `libxkbcommon` 與 OpenGL。

第一次編譯會從 LiveKit 的 GitHub 下載預先編好的 WebRTC（約 270 MB，解開後約 1.1 GB）。不需要語音時加上 `--no-default-features --features video`，就不會下載。之後編譯另一種版本（例如 `--release`）會再下載一次；想重用已經下載的，把環境變數 `LK_CUSTOM_WEBRTC` 設成 `target/debug/build/scratch/…/mac-arm64-release` 資料夾。

其他指令：

| 指令 | 用途 |
| --- | --- |
| `cargo test` | 單元測試 |
| `cargo run -- --shots <資料夾> [場景…]` | 不開視窗，把畫面存成 PNG；場景後面可以接動作，例如 `server@menu:80:233,wait:0.2` |
| `cargo run -- --film <資料夾> <場景>` | 和 `--shots` 相同，但開一個看得到的視窗，用來測試影片（靜音）；步驟寫在 `src/shots.rs` 開頭 |
| `RICECALL_LOGIN=<帳號:密碼> cargo run -- --server --shots <資料夾> live@login,wait:1,main,save:home` | 登入後照步驟操作並存圖 |
| `RICECALL_LOGINS=<帳號:密碼>,<帳號:密碼> cargo test two_people -- --ignored --nocapture` | 兩個帳號在測試用的 Main Service 上互動；第一個帳號要是語音群的群主。預設用群 80000001，`RICECALL_GROUP=<群 ID>` 可以換 |
| `RICECALL_LOGINS=… cargo test a_voice_reaches -- --ignored --nocapture` | 一個帳號說話、另一個聽，比對聲音；不使用真的麥克風與喇叭 |
| `RICECALL_LOGINS=… cargo test a_lost_voice -- --ignored --nocapture` | 語音斷線、全部斷線超過 30 秒，再恢復 |
| `RICECALL_LOGINS=… cargo test both_voices -- --ignored --nocapture` | 兩人都拿麥，全部斷線 5、45、65 秒後再確認兩個方向都聽得到；約 4 分鐘，電腦要空著 |
| `RICECALL_LOGINS=… cargo test speak_in_turns -- --ignored --nocapture` | 輪流拿麥說話；`ends_at_the_start` 是有人剛進頻道時說話的人放麥，`wrong_sounds` 確認比對聲音的方法分得出錯的聲音 |
| `RICECALL_LOGINS=… cargo test over_https -- --ignored --nocapture` | 經過本機的 HTTPS 反向代理登入、聊天、語音、重連 |
| `RICECALL_LOGINS=… cargo test closed_and_opened -- --ignored --nocapture` | 關掉再開，確認自動登入 |
| `RICECALL_LOGINS=… cargo test seldom_said -- --ignored --nocapture` | 頻道位元率、換發憑證、附圖的公告 |
| `RICECALL_LOGINS=<三個帳號> cargo test three_people -- --ignored --nocapture` | 排麥順序、兩人同時說話、拒絕申請 |
| `tools/make_app.sh` | 把 release 版包成 `target/RiceCall Rust.app`，讓 macOS 用這個名字詢問麥克風與系統聲音的權限；沒有簽章，只能在自己的 Mac 上試 |
| `cargo run --example compare -- <App 截圖> <這一版> <輸出>` | 把 App 和這一版的截圖並排，並標出差別 |
| `cargo run --example sheet -- <out.png> <欄數> <圖…>` | 把多張截圖併成一張方便比較 |
| `python3 tools/convert_assets.py <App 的 public/>` | 把原始碼用到的圖放進 `assets/img`：SVG 轉成 PNG，PNG、JPG、WebP、GIF 直接複製，用不到的刪掉 |
| `python3 tools/copy_locales.py <RiceCallStaticJson 的 docs/locales>` | 更新 8 種語言的文字 |

設定存在系統的設定資料夾（macOS 是 `~/Library/Application Support/RiceCallRust/settings.json`）。再開一次程式會是第二個帳號，設定放在 `RiceCallRust-2`；`--profile=<名稱>` 可以指定名稱。想用另一份設定試，就設環境變數 `RICECALL_RUST_DATA=<資料夾>`。

## 程式怎麼分

| 位置 | 內容 |
| --- | --- |
| `src/data/` | 資料型別和 `Store`。畫面只透過 `changes.rs` 的方法改資料：有連線時送出事件，沒連線時直接改假資料（`fake.rs`） |
| `src/net/` | HTTP、Socket.IO 與登入流程；收到的 JSON 由 `src/data/wire.rs` 和 `live.rs` 變成畫面用的型別 |
| `src/voice/` | 麥克風、喇叭、說話偵測與 mediasoup 連線；自己的執行緒，畫面只說「應該是什麼狀態」 |
| `src/video/` | 影片卡片，以及按下播放後疊在上面的系統網頁元件 |
| `src/views/` | 主視窗的畫面；每個畫面是「狀態 → 元素樹」的函式 |
| `src/popups/` | 彈窗，每一種是一個獨立的系統視窗 |
| `src/text/` | 訊息與公告的 HTML、Markdown，以及輸入框裡每個字的樣子 |
| `src/actions.rs`、`audio.rs`、`tray.rs`、`storage.rs` | 快捷鍵、音效、系統匣、設定檔 |
| `src/autostart.rs` | 開機自動啟動 |
| `src/accounts.rs`、`keys.rs` | 記住的帳號與登入頁；各系統怎麼加密密碼 |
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
| fontique、skrifa | 找系統字型、讀字型裡的點陣字 | MIT 或 Apache-2.0 |
| vello_cpu | 在 Windows 上把字的外框畫成粗體與斜體；egui 也用同一個 | MIT 或 Apache-2.0 |
| image | 讀 PNG、JPEG、WebP、GIF | MIT 或 Apache-2.0 |
| pulldown-cmark | 解析 Markdown | MIT |
| rfd | 系統的選檔、存檔視窗 | MIT |
| arboard | 輸入框選單的「貼上」讀剪貼簿；egui 也用同一個 | MIT 或 Apache-2.0 |
| serde_json | 讀寫設定、讀語言檔 | MIT 或 Apache-2.0 |
| cpal | 麥克風與喇叭 | Apache-2.0 |
| libwebrtc（可選） | 語音連線、Opus、抖動緩衝、回音消除、降噪 | Apache-2.0；內含的 WebRTC 是 BSD-3-Clause |
| futures-core、futures-executor（可選） | 等待 libwebrtc 的結果 | MIT 或 Apache-2.0 |
| nanomp3 | 解開 MP3 音效 | MIT 或 Apache-2.0 |
| wry（可選） | 播影片用的系統網頁元件（macOS、Windows） | MIT 或 Apache-2.0 |
| objc2 系列（可選，macOS） | 把網頁元件放進視窗、裁切與挖洞 | MIT；其中部分是 Zlib、Apache-2.0 或 MIT |
| windows（Windows） | 影片元件的裁切與挖洞、加密記住的密碼、開機自動啟動、讓自動隱藏的工作列叫得出來 | MIT 或 Apache-2.0 |
| tray-icon（含 muda） | 系統匣圖示與選單（macOS、Windows） | MIT 或 Apache-2.0 |
| sys-locale | 系統語言 | MIT 或 Apache-2.0 |
| ureq | HTTP | MIT 或 Apache-2.0 |
| tungstenite | WebSocket；上面的 Socket.IO 協定是自己寫的 | MIT 或 Apache-2.0 |
| rustls、rustls-platform-verifier | HTTPS 與 WSS；憑證由作業系統檢查 | MIT 或 Apache-2.0 |
| ring | rustls 用的加密；Linux 上加密記住的密碼 | Apache-2.0 和 ISC |
| secret-service（Linux） | 讀寫桌面的鑰匙圈 | MIT 或 Apache-2.0 |
| base64 | 把加密後的密碼寫成文字、讀登入憑證 | MIT 或 Apache-2.0 |
| rcgen（只用在測試） | 產生測試用的憑證 | MIT 或 Apache-2.0 |
| miniz_oxide | 壓縮內嵌的語言檔 | MIT、Zlib 或 Apache-2.0 |

圖片、音效與文字來自 RiceCall App 和 RiceCallStaticJson。`assets/img/icon` 的符號用 `tools/convert_icons.py` 從 App 轉出：公告編輯器的按鈕是 Bootstrap Icons（MIT），其他是 Font Awesome 5 Free（CC BY 4.0）。

## 授權

程式碼採用 [MIT 授權](LICENSE)。
