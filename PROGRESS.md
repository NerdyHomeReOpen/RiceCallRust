# 進度

狀態：完成＝和參考畫面對照過；部分＝能看但缺東西；沒做＝還沒開始。

## 1–3 主視窗

| 畫面 | 狀態 | 已知差異 |
| --- | --- | --- |
| 視窗外框、標題列、分頁 | 完成 | 文字粗細在 macOS 上照 Chrome 調過；深色底上的白字仍比 Chrome 略細 |
| 主選單、狀態、通知選單 | 完成 | 和 App 一樣有 8 種語言（沒有日文） |
| 登入、登入中、註冊、更換伺服器 | 完成 | 沒有 `--server` 時，登入是假的，約一秒後進首頁 |
| 首頁、個人專屬、搜尋、公告 | 完成 | 只顯示這台電腦上的服務給的公告圖片 |
| 好友頁 | 完成 | 「最近聯絡人」和 App 一樣是空的 |
| 語音群頁（頻道樹、公告、訊息、麥克風與音量） | 完成 | 秀場不做 |

## 4–5 彈窗與選單

| 畫面 | 狀態 | 已知差異 |
| --- | --- | --- |
| 右鍵選單、個人名片、表情選擇器 | 完成 | App 的第二頁表情從網路載入，這裡用系統字型的表情 |
| 輸入框的剪下、複製、貼上選單，選取並複製訊息的文字 | 完成 | |
| 往上捲時的「n 則新訊息」 | 完成 | 語音群和私訊都有；按 Esc 回到最新的訊息 |
| 對話框 | 完成 | |
| 小型表單彈窗（22 種） | 完成 | |
| 個人資料、私訊 | 完成 | 可以選圖片或貼上圖片；輸入框裡以縮圖顯示 |
| 系統設定 | 完成 | 檢查更新沒有作用 |
| 群設定、頻道設定 | 完成 | 公告編輯器見下方第 6 項 |
| 關於、頻道事件、聊天紀錄、創建語音群、頻道排序、好友驗證、會員邀請 | 完成 | |
| 更換主題、圖片裁切 | 完成 | 可以選自己的圖片檔；主題會立刻套用 |
| 連線診斷 | 完成 | 過程是演出來的，沒有真的連線；匯出報表會存檔 |

## 6 不需要連線的功能

「完成」的項目都有自動測試或截圖；沒有實際操作過的列在「還沒實際試過」。

| 功能 | 狀態 | 已知差異 |
| --- | --- | --- |
| 設定、主題、語言存檔，重開後還在 | 完成 | |
| 字型、字體大小、總在最上層、關閉時縮到系統匣 | 完成 | |
| 開機自動啟動 | 寫了，沒有真的打開過 | 開關顯示系統目前的狀態，按確定才寫入。macOS 寫 `~/Library/LaunchAgents`，Linux 寫 `~/.config/autostart`，Windows 寫登錄檔的 `Run`；啟動時帶著和現在一樣的參數（例如 `--server`）。macOS 的檔案用系統的 `plutil` 驗證過，Windows 通過型別檢查 |
| 自動勿擾（全螢幕時） | 和 App 相同 | App 的這個選項是停用的，標示「即將推出」，背後沒有功能。這一版也一樣 |
| 自動閒置 | 完成 | 只看主視窗的操作，不看整台電腦 |
| 8 種語言 | 完成 | App 的選單沒有日文，這一版也沒有 |
| 輸入框：Enter 送出、Shift+Enter 換行、空一行是新段落 | 完成 | |
| 輸入框：字體大小、顏色、粗體、斜體、底線、表情 | 完成 | 樣式與表情直接顯示在框裡 |
| 禁言、僅限管理員、訪客的字數與等待時間 | 完成 | 和 App 一樣，不能送時按 Enter 沒有反應 |
| 公告編輯器：字型、大小、對齊、顏色、表情、預覽 | 完成 | 標題、清單、引用在框裡是 Markdown 記號，儲存時變成標籤 |
| 訊息、公告的 Markdown 與 HTML | 完成 | 只顯示本機服務上的圖片，其他圖片以連結顯示；影片見第 9 項 |
| 提示音 | 完成 | |
| 系統匣（macOS、Windows） | 完成 | Linux 需要 GTK，所以沒有 |
| 快捷鍵 | 完成 | 只在主視窗有焦點時有效，和 App 相同；「開啟主視窗」鍵在 App 裡也還沒做 |

### 第 6 項還沒實際試過

要親手試的項目和步驟都在 [docs/try-by-hand.md](docs/try-by-hand.md)。

- 用中文輸入法實際打字：只看過程式與文件，沒有在真的視窗裡打過。
- 系統匣圖示與選單的樣子、視窗隱藏後再出現的樣子。程式隱藏與顯示的流程跑過，沒有當機。
- 喇叭播出的聲音：只播過無聲的測試。
- 選資料夾的系統視窗。
- Linux：沒有編譯過。Windows 試過兩次，結果看 [docs/windows.md](docs/windows.md#在-windows-上試的結果)。

## 7 連到本機的 Main Service

用測試帳號在 `http://localhost:4500` 試的。「試過」的項目都由自動情境實際跑過：兩個帳號同時在線，一邊操作，另一邊確認看到結果。

| 功能 | 狀態 |
| --- | --- |
| 登入、密碼錯誤、停權帳號、註冊、含 HTML 的名稱 | 試過 |
| 首頁的公告、推薦、官方群，語音群清單、收藏、依名稱搜尋、輸入群 ID 進群 | 試過 |
| 進群、離開、換頻道、頻道密碼、成員與頻道事件即時更新 | 試過 |
| 頻道訊息、廣播、文字禁言、群名片 | 試過 |
| 私訊、抖動視窗、聊天紀錄 | 試過 |
| 圖片：頭像、群頭像、訊息裡的圖片（上傳與顯示） | 試過 |
| 好友：依 ID 搜尋、申請、同意、分組、備註、刪除、封鎖、動態、好友所在的群 | 試過 |
| 頻道：建立、改名、私人與密碼、排序、刪除 | 試過 |
| 群設定、成員名單、移動、踢出頻道、踢出群、解除封鎖、退出會員 | 試過 |
| 會員：申請、同意、邀請、接受；頻道管理員權限 | 試過 |
| 排麥：上麥、下麥、排隊、剩餘秒數、加時間、控麥、直接上麥、抱上麥、移出 | 試過 |
| 創建語音群 | 試過 |
| 斷線後自動重連並回到原本的群 | 試過（中間放一個會斷掉的轉送程式） |
| 同一帳號在別處登入時登出 | 試過 |
| 斷線超過 30 秒後只顯示讀取動畫，恢復後回到原本的群 | 試過 |
| 服務換發新的登入憑證 | 試過：真的憑證，但「換發」事件由測試的中間人送出，因為測試服務要等憑證過期才會換發。之後的請求和重連都用新的憑證 |
| 公告裡的圖片（輪播與內文） | 試過：圖片上傳到測試服務，中間人把網址加進公告，因為測試資料沒有附圖的公告 |
| 排麥順序上移、下移，拒絕好友或會員申請 | 試過（三個帳號） |
| 記住帳號、重開後自動登入、登出後不再自動登入 | 試過，見下面 |
| 憑證過期時換一張新的，再重送原本的請求 | 自動測試（假的服務） |
| 忘記密碼、檢舉 | 和 App 一樣用瀏覽器打開官網的網頁 |

已知差異：系統通知在收到時就翻成當時的語言，之後切換語言不會再翻一次。

### 記住帳號與自動登入

照 App 的規則。

| 系統 | 記住什麼 | 狀態 |
| --- | --- | --- |
| macOS | 只有帳號，密碼自己輸入；不碰鑰匙圈 | 對測試服務試過 |
| Windows | 密碼用系統加密（DPAPI）後存在設定檔 | 寫了，沒試過。加密的部分通過 Windows 的型別檢查 |
| Linux | 有鑰匙圈時，密碼加密後存在設定檔，金鑰放在鑰匙圈；沒有就只記帳號 | 寫了，沒試過。加密的部分在 macOS 上通過型別檢查 |

- 密碼解不開時帳號還在、密碼空白，不跳錯誤。手動輸入已記住的帳號也會帶出密碼。都有自動測試。
- 自動登入和 App 一樣：登入後把憑證存在設定檔，下次啟動先向服務確認。服務說登入失效、停權或未啟用時才清掉；連不上時保留，下次再試。設定檔只有自己的使用者能讀（macOS、Linux）。
- **App 的「自動登入」勾選其實沒有作用**：App 會記下勾選，但不管有沒有勾都會自動登入。這一版照樣做。
- 不同：登入成功後清空密碼欄。App 在沒有記住帳號時，登出後密碼還留在欄位裡。

## 11 加密連線（HTTPS、WSS）

| 項目 | 狀態 |
| --- | --- |
| 登入、上傳圖片、聊天、語音的信令、斷線重連都經過 HTTPS 與 WSS | 試過：測試服務前面放一個本機的反向代理，用當場產生的憑證 |
| 憑證沒人擔保、過期、名稱不符時拒絕 | 自動測試。拒絕發生在握手時，密碼還沒送出 |
| 兩邊同時大量傳送 | 自動測試 |

- 憑證由作業系統檢查，所有版本都一樣，沒有可以關掉檢查的設定。只有本專案的測試程式能信任自己的憑證（`src/net/tls.rs`，`cfg(test)`）。
- 網址仍然只接受這台電腦（`src/net/http.rs` 的 `Address::parse`）。決定連到別的服務時要改的就是那裡，還有 `is_here` 和 `socket.rs` 的 `open`。
- 加密用 ring，沒有抗量子的金鑰交換，rustls 因此不建議用它。替代的 aws-lc-rs 要另外編譯一個大的 C 函式庫，Windows 的做法決定後可以再換，只要改 `provider()`。

## 8 語音

用 `libwebrtc`（LiveKit 的 Rust 套件，裡面是 Google 的 WebRTC）連 mediasoup，**可行**。mediasoup-client 的流程（建立傳輸、連線、送出、接收、本地組 SDP）是照著目前 App 用的版本在 `src/voice/` 自己寫的，只支援 Opus 聲音。

用兩個測試帳號、假的麥克風與喇叭（固定旋律，不經過真的裝置）對 `localhost:4500` 試的結果：

- 收到的旋律 32 個音全部正確，左右聲道分開。整段對齊時的相似度從 44% 到 100% 都有，因為 WebRTC 會把某些片段放快或放慢，剛連上和斷線後最明顯；所以是否聽得到用逐個音比對，靜音、少一半的音、打亂順序都會被認出來。
- 開始說話到對方畫面亮起說話圖示：約 60 ms（同一台電腦）。

| 功能 | 狀態 |
| --- | --- |
| 拿麥後送出聲音、聽到同頻道的人、兩人同時說話、換頻道後繼續、切到首頁分頁時繼續、放麥與離開後關閉連線 | 試過 |
| 錄音：別人和自己的聲音存成一個 WAV | 試過，錄到的旋律和原音 99.9% 相似 |
| 自己與別人的說話圖示、麥克風音量圖示與音量條、語音延遲 | 試過 |
| 不聽某個人的聲音 | 試過 |
| 說話偵測（算法和 App 相同）、門檻、按鍵說話、麥克風音量、麥克風增強、喇叭音量 | 自動測試 |
| 回音消除、降噪（WebRTC 的模組） | 自動測試：回音降低 20 dB 以上，穩定雜音降低 8 dB 以上 |
| 列出並選擇麥克風與喇叭 | 清單試過；切換到另一個裝置沒試過 |
| 真的麥克風收音，經過測試服務送到另一個帳號 | 試過（使用者允許後，內建麥克風兩次各 6 秒）。只確認對方收到有音量的聲音，沒有存下來，也沒有用人聲判斷音質 |
| 真的喇叭播出別人的聲音 | 寫了，沒試過：會發出聲音 |
| 連線中斷後重連（間隔 2、4、6 秒，最多三次） | 試過：只斷語音，以及全部斷線 5 秒和 45 秒，兩個方向都會自己恢復，放麥的人也聽得到。超過 60 秒時服務會把人移出語音群，和 App 一樣回到首頁，重新進群後正常 |
| 輪流拿麥說話；剛進頻道時說話的人正好放麥 | 試過 |
| 頻道位元率改變 | 試過：64k 的頻道實際送出約 83 kbit/s，改成 256k 後約 278 kbit/s，改回來也有效 |
| 混音：把系統聲音加進自己的聲音送出 | 用假的系統聲音試過，對方收到的旋律 32 個音全對。真的系統聲音寫了，沒試過：macOS 要使用者按允許 |

沒有 `--server` 時，拿麥會打開麥克風讓音量條動，可以當麥克風測試；聲音不會送到任何地方。

已知差異：錄音格式選 MP3 時仍存成 WAV（App 是另外帶一個 ffmpeg 來轉）；離開語音群時錄音會自動結束。麥克風或喇叭在使用中被拔掉時不會自動換到另一個，要重新拿麥。正式版的 macOS 安裝檔要附上麥克風與系統聲音的用途說明（`NSMicrophoneUsageDescription`、`NSAudioCaptureUsageDescription`）；現在從終端機執行，權限算在終端機。

混音的規則照 App：拿著麥時才能開，放開麥、被控麥或換頻道就自動關掉；不必按著說話鍵；送出的音量不受麥克風音量影響。錄的是系統預設喇叭播出的所有聲音，也包含 RiceCall 播出的別人的聲音，所以別人會聽到自己的回音，App 應該也是如此（從程式碼看，沒有實測）。限制：macOS 要 14.6 以上，而且耳機的麥克風和喇叭是同一個裝置時不能混音；Linux 不能混音。

## 9 在 App 裡播 YouTube、Twitch、Kick

**可行**（macOS 和 Windows 都看過）。用 `wry` 把系統內建的網頁元件（macOS 是 WKWebView，Windows 是 WebView2）疊在卡片上，沒有打包瀏覽器。假資料的「掛機睡覺」頻道公告裡有三個平台各一張卡片可以試。

| 平台 | 結果（靜音測試） |
| --- | --- |
| YouTube | 能播，1280×720，沒有錯誤 153 |
| Twitch | 能播，1920×1080；開頭會先播 Twitch 的廣告 |
| Kick | 能播，1280×720 |

做法：

- 平常只畫卡片（平台、名稱、播放鈕）。按下播放才建立元件；按關閉、捲動清單裡的卡片消失、換頁面、換頻道或離開群，元件就銷毀，它的程序也跟著結束。一次只播一個，播另一個會先關掉前一個。
- 元件載入 `http://localhost:<埠>` 上我們自己的小頁面，影片在裡面的 iframe。這個服務在第一次播放時才啟動，只回應這三種影片的頁面。
- 元件不留 Cookie 與紀錄，不能下載、不能用麥克風和攝影機；影片裡的連結用系統的瀏覽器開啟。

記憶體（除錯版，macOS 的「記憶體」數字，包含系統替它開的 WebContent、GPU、Networking 程序）：

| 情況 | YouTube | Twitch | Kick |
| --- | --- | --- | --- |
| 播放前 | 129 MB | 128 MB | 128 MB |
| 播放中 | 約 370 MB | 約 470 MB | 約 345 MB |
| 關閉後 | 153 MB | 153 MB | 153 MB |

release 版：YouTube 播放前 128 MB、播放中 289 MB、關閉後 184 MB；Twitch 播放中（廣告）544 MB。Kick 測試時頻道剛好離線，元件會顯示「Offline」，沒有量到播放中的數字。Twitch 的用量差很多，和它自己的頁面、廣告有關。

關閉後多出的部分（除錯版約 25 MB，release 版約 56 MB），是系統留著的 GPU 程序和 App 已載入的 WebKit。

| 問題 | 結果 |
| --- | --- |
| 元件蓋在選單、名片、提示文字上 | 在元件上依選單的形狀挖洞，影片繼續播，不必整個隱藏（看過實際視窗）。macOS 用圖層遮罩，Windows 用視窗區域。選單開著時，影片範圍的滑鼠都交給 App，所以點影片會關閉選單 |
| 捲動 | 位置會跟上（看過實際視窗）；超出清單的部分被裁掉，不會蓋到標題列。整個捲出畫面時繼續播放，捲回來還在 |
| 視窗縮放 | 位置與大小會跟上，網頁也會重新排版 |
| 滑鼠在影片上轉滾輪 | 元件會吃掉滾輪，所以由頁面轉交給 App；清單照常捲動 |

還沒確認：

- 捲動很快時元件會不會慢一格。
- 影片的聲音（測試都靜音）。
- Linux 沒有做：`wry` 在 Linux 需要 GTK，所以改用瀏覽器開啟。

已知差異：彈窗裡（私訊、聊天紀錄）的影片卡片會用瀏覽器開啟，因為元件只放在主視窗。視窗完全被遮住或螢幕鎖定時按播放，要等看得到視窗才會開始。

## 和 App 0.5.3 逐項對照

基準是 App commit `adafb92d`（0.5.3）。上一次照 `8348ac79`（0.5.2）用截圖比，這一次逐一讀 App 每個元件的程式碼，截圖只用來確認。

- 相同：讀過程式碼，沒有要改的。
- 已改：找到不同，這次改成和 App 一樣。
- 不同：知道不同而且留著，原因寫在旁邊。

App 自己的錯誤不修，只有這三個 App 已經開 issue 的照修好的樣子做：RiceCall#534（字體大小）、#535（數字欄邊打邊改）、#536（Esc）。

### 主視窗

| App 元件 | 結果 | 說明 |
| --- | --- | --- |
| `layout/header`、`MainTabItem` | 已改 | 群的資料到了才出現群的分頁；切換狀態會告訴服務，閒置一段時間自動改成閒置 |
| `layout/auth-header`、`layout/popup-header`、`layout/window-frame` | 相同 | |
| `features/maximized-popup`、`providers/InAppPopup` | 不需要 | 只有網頁版用到 |
| `features/status-dropdown`、`StatusItem`、`features/notification-menu`、`NotificationMenuItem` | 相同 | |
| `features/notification-toaster` | 相同 | |
| `features/loading-overlay`、`ui/loading-spinner`、`providers/Loading` | 相同 | |
| `features/favorite-tip` | 相同 | |
| `pages/login` | 相同 | |
| `pages/register`、`RegisterField` | 已改 | 等待時顯示「註冊中」；成功後要按確定才回登入頁 |
| `pages/change-environment`、`EnvironmentOption` | 不同 | 按鈕和詢問相同，但不會真的換服務：這一版只連這台電腦 |
| `pages/home`：`HomePageHeader`、`HomePageContent`、`HomePageNotAvailable` | 已改 | 公告、推薦、系統通知每 10 分鐘重讀；公告照發布時間排；箭頭換頁有滑動。滑過公告圖不會放大 1%（不同，沒做） |
| `ServerSearchBar`、`SearchResultItem` | 已改 | 邊打邊搜尋的間隔、完全相同的群、自己的群、Enter 與選擇後的行為 |
| `HomePagePersonalExclusive`、`ServerList`、`ServerCard`、`RecommendServerCard` | 已改 | 最近的群照上次進入的時間排；推薦照服務給的順序；卡片選單照卡片的種類 |
| `pages/friend`：`FriendPageHeader`、`FriendPageSidebar`、`FriendPageContent`、`FriendGroupTab`、`FriendTab`、`RecentTab`、`FriendActivity` | 已改 | 撤回好友申請前先問；動態的文字可以選取；點好友所在的群也會選取那一列 |
| `pages/server`：`ServerPageSidebar`、`ChannelTab`、`CategoryTab`、`UserTab`、`QueueMemberTab` | 已改 | 權限改成照每個頻道；延遲未知時顯示「-」；成員照進頻道的時間排；拖曳時有半透明的列跟著游標；移動、踢出、清空麥序前先問 |
| `ServerPageContent`、`MessageInputBox` | 已改 | 小工具列有滑動動畫；輸入框隨內容長高；換到訊息最下面是直接跳到，App 是滑過去（不同） |
| `MicButton`、`MicModeMenu`、`MicVolumeSlider`、`SpeakerVolumeSlider`、`features/mic-context-menu`、`MicContextMenuItem` | 已改 | 音量圖示上可以用滾輪調整，一格 4；混音圖示會動 |
| `VoiceModeButton`、`VoiceModeMenu` | 已改 | 等服務回覆時有遮罩和轉圈圖 |
| `ShowFrame` | 不同 | 秀場不做 |

### 共用元件

| App 元件 | 結果 | 說明 |
| --- | --- | --- |
| `features/message-content`、`ChannelMessage`、`DirectMessage`、`PromptMessage`、`features/unread-message-alert` | 已改 | 訊息的文字可以選取、按右鍵複製；提示訊息裡的人有選單 |
| `features/markdown-content` | 已改 | 程式碼區塊有顏色、不換行。顏色是自己的小程式分的，少見的寫法會和 App 不同 |
| `features/action-link` | 已改 | 進群邀請的連結顯示成卡片，按「進入語音群」就進去 |
| `features/announcement-content` | 不同 | 影片是卡片，按播放才載入 |
| `features/announcement-editor`、`VideoField` | 已改 | 工具列的欄位寬度跟著字體大小；標題、清單、引用在框裡是 Markdown 記號（不同） |
| `features/announcement-setting-page`、`ui/setting-list` | 相同 | |
| `features/user-info-card`、`features/level-icon` | 相同 | |
| `features/badge-item`、`features/badge-list`、`features/badge-info-card` | 已改 | 展示期限過了的徽章不再顯示 |
| `features/request-list`、`RequestItem` | 相同 | |
| `ui/context-menu`、`ContextMenuItem`、`providers/ContextMenu`、`providers/TextFieldMenu` | 相同 | |
| `ui/color-picker`、`ui/tooltip`、`ui/send-button`、`ui/image-viewer`、`providers/ImageViewer` | 相同 | |
| `ui/emoji-picker`、`EmojiItem` | 不同 | 第二頁用系統字型的表情，而且比較少；App 從網路載入圖片 |

### 右鍵選單

`context-menu.ts` 與 `hooks/context-menus` 的 22 個檔案都對過項目、順序、顯示和停用的條件。

| App 選單 | 結果 | 說明 |
| --- | --- | --- |
| `useChannelContextMenu`、`useChannelListContextMenu`、`useMemberContextMenu`、`useMemberManagementContextMenu`、`useQueueMemberContextMenu` | 已改 | 照該頻道的權限決定；補上官方人員的「踢出該頻道所有使用者」「踢出該群所有使用者」 |
| `useMessageContextMenu`、`useMessageAreaContextMenu`、`useDirectMessageAreaContextMenu`、`useAnnouncementAreaContextMenu`、`usePromptMessageContextMenu` | 已改 | 有選取文字時可以複製 |
| `useServerCardContextMenu`、`useRecommendServerContextMenu`、`useServerSettingContextMenu`、`useServerSettingMemberContextMenu`、`useServerSettingBlockedMemberContextMenu`、`useChannelSettingBlockedMemberContextMenu`、`useChannelSettingModeratorContextMenu` | 已改 | 從首頁打開別的群的設定時，用那個群的權限；檢舉連結帶群 ID |
| `useHeaderContextMenu`、`useFriendGroupContextMenu`、`useFriendTabContextMenu`、`useChannelEventContextMenu`、`useTextFieldContextMenu` | 相同 | |

### 彈窗

每一種彈窗只有一個視窗（私訊和個人資料是每個人一個）；再打開一次會換成新的，不搶鍵盤焦點，只有頻道密碼例外。這些這次都改成和 App 一樣。

| App 彈窗 | 結果 | 說明 |
| --- | --- | --- |
| `about`、`StaffCard` | 已改 | 團隊成員的 ID 可以選取 |
| `app-update` | 不同 | 畫面相同；不會真的檢查更新 |
| `apply-friend`、`apply-member`、`invite-member`（各含 `SendSection`、`SentSection`、`EditSection`） | 已改 | 會帶出上次送出的內容，可以修改 |
| `approve-friend`、`search-user`、`create-friend-group`、`edit-friend-group-name`、`edit-friend-note`、`edit-nickname` | 相同 | |
| `block-member`、`kick-member-from-channel`、`kick-member-from-server` | 已改 | 換時間單位時，選好的數字會留著 |
| `change-theme` | 已改 | 自訂主題超過 7 個時，刪掉一個會補上更早的 |
| `channel-event` | 已改 | 離開的人仍然看得到 |
| `channel-password`、`create-channel`、`edit-channel-name` | 相同 | |
| `channel-setting`：`ChannelInfoPage`、`AccessPermissionPage`、`SpeakingPermissionPage`、`TextPermissionPage`、`ModeratorManagementPage`、`BlacklistPage` | 已改 | 照該頻道的權限；數字欄有上下按鈕，也能用上下鍵 |
| `chat-history`、`PageButtons` | 已改 | 顯示群名片；文字可以選取；好友分組每次打開都是展開的 |
| `create-server` | 相同 | |
| `dialog` | 已改 | 內容裡的影片不顯示 |
| `direct-message`、`PersonHeader`、`PersonAvatar`、`WindowButtons` | 已改 | 關掉後再打開是空的；可以複製文字；檢舉連結帶使用者 ID |
| `edit-channel-order`、它的 `ChannelTab` 與 `CategoryTab` | 不同 | 視窗開著時新增或刪除的頻道會馬上出現；App 要關掉重開才看得到 |
| `friend-verification`、`member-invitation`、`MemberInvitationItem` | 相同 | |
| `image-cropper` | 已改 | 游標離開圖片後要重新按住才能移動 |
| `invite-friend`、`FriendGroup`、`FriendRow` | 已改 | 顯示「備註 (名稱)」；送出的是和 App 一樣的邀請卡片 |
| `member-application-setting` | 已改 | 說明最多 200 字 |
| `members-only-server` | 已改 | 可以用 Esc 關閉 |
| `network-diagnosis` | 不同 | 過程是演出來的，沒有真的連線；紀錄可以選取（已改） |
| `rtc-disconnect` | 已改 | 自己的聲音傳送中斷時會跳出來 |
| `server-announcement`、`server-app`、`server-broadcast` | 相同 | |
| `server-setting`：`ServerInfoPage`、`AccessPermissionPage`、`MemberManagementPage`、`MemberApplicationPage`、`BlacklistPage` | 已改 | 「已複製」兩秒後變回「複製」；日期照電腦的地區寫 |
| `system-setting`：`BasicSettingPage`、`AudioSettingPage`、`VoiceSettingPage`、`PrivacySettingPage`、`HotKeySettingPage`、`HotKeyField`、`FileSettingPage`、`SoundSettingPage`、`UpdateSettingPage` | 已改 | 選過的字型不在電腦上時仍顯示它的名稱。字型清單的每一項不用自己的字型畫（不同，全部載入太占記憶體）；MP3 錄音、檢查更新沒有作用（不同） |
| `user-info`、`BadgeRow`、`ServerCard` | 已改 | 沒有國家時不會自動選第一個；最近的群照上次進入的時間排；文字可以選取；點帳號複製的內容和 App 一樣。生日的清單不列還沒到的月份與日期，App 列成灰色（不同） |

### 畫面以外

| App 的部分 | 結果 | 說明 |
| --- | --- | --- |
| `SocketManager`、`main/socket`、`shared/main-service-socket` | 已改 | 照 0.5.3：重新連線後補上中間錯過的改變；進群等待、逾時和拒絕的處理 |
| `useSFUTransport`、`WebRTC`、`useSpeakerAudio` | 已改 | 照 0.5.3：短暫斷線時留著好的連線，只補變動的人；麥克風會一直重試。聽別人的連線建不起來時最多重試 3 次（不同，App 等下一次進頻道） |
| `useMicAudio`、`detect-speaking`、`previous-volume`、`useAudioContext`、`useSharedRefs`、`useMixAudio` | 相同 | |
| `useRecording`、`main/record` | 不同 | 只能存成 WAV；檔名已改成和 App 一樣 |
| `SoundPlayer`、`ActionScanner`、`LocateMe`、`StoreSyncer`、`I18n` | 已改 | 進群後捲到自己所在的位置；關掉某人的聲音重開後還記得 |
| `utils/language` 的日期和時間 | 已改 | 照電腦的時區與地區，以前固定是台灣。波斯曆沒做（不同） |
| `main/tray`、視窗標題 | 已改 | 顯示使用者名稱 |
| `main/instance` | 已改 | 再開一次程式會是另一個帳號，有自己的設定；也可以用 `--profile=<名稱>` |
| `main/accounts`、`main/auth`、`main/api`、`main/window`、`main/text-field`、`main/custom-themes`、`main/i18n`、`main/system-settings` | 相同 | |
| `main/app-update`、`main/network`、`main/env` | 不同 | 不做真的檢查更新、真的連線診斷、連到別的服務 |
| `main/discord` | 不同 | 沒做 Discord 的遊戲狀態 |
| `ricecall://` 連結 | 不同 | 沒做 |

### 還有的差別

看得出來的：

| 地方 | 差別 | 原因 |
| --- | --- | --- |
| 文字 | 筆畫左右的邊是灰色，App 在 Windows 上是彩色的 ClearType。哪些大小會這樣，看 [docs/windows.md](docs/windows.md#英文和數字清不清楚) | 要自己的 shader |
| 公告裡的影片 | 是卡片，按播放才載入；App 直接放網頁播放器 | 沒有瀏覽器核心，播放時才疊上系統的網頁元件 |
| 表情的第二頁 | 用系統字型的表情，數量比較少 | App 從網路載入圖片 |
| 程式碼區塊 | 少見的寫法顏色不同 | 用自己的小程式分顏色 |
| 首頁的公告圖 | 滑過時不會放大 1% | 沒做 |
| 訊息最下面 | 直接跳到，沒有滑過去 | 沒做 |
| 設定的字型清單 | 每一項都用一般的字型 | 載入電腦上所有字型太占記憶體 |
| 數字欄的上下按鈕 | 樣子只是接近 | App 用瀏覽器內建的按鈕 |

操作時才會發現的：

- 錄音選 MP3 時仍存成 WAV。
- 「檢查更新」沒有作用，更新視窗不會自己跳出來。
- 秀場的入口沒有功能。
- 連線診斷的過程是演出來的，沒有真的連線。
- 沒有 Discord 的遊戲狀態，也不能用 `ricecall://` 連結打開。
- 只連這台電腦上的服務。

和 App 不同但看不出來的：

- 聽到聲音才算「說話中」的門檻比 App 高一點點。斷線後約 16 秒內，解碼器在靜音時會留下聽不到的雜值；App 的算法是大於 0 就算說話，可能會因此一直亮著（沒有實測）。
- 語音連線 10 秒還沒建好就關掉重建，App 沒有這個上限。

### 截圖比對

比較的方法：`--shots <資料夾> app` 用和 App 截圖相同的內容畫出 100% 大小的圖，再用 `cargo run --example compare -- <App 截圖> <這一版> <輸出>` 並排，並標出差別。

照 0.5.2 比過 120 張中的 119 張，差別多半在 0.1–1.6%，剩下的是文字邊緣的畫法。少的一張是連線診斷：App 的截圖是網頁版，只有一行字。0.5.3 的畫面沒有改變，所以沒有重拍；這次改完後，同樣的 119 張和改之前的只差在會動的圖。

## 大小、記憶體與 CPU

release 版，Apple 晶片的 Mac，假資料，視窗開著不動。記憶體是 `footprint` 的數字（和「活動監視器」相同），啟動約 20 秒後量。

2026-12-29 畫面改完後：

| 編譯方式 | 執行檔 |
| --- | --- |
| 全部功能 | 23.1 MB（上次 24.2 MB） |
| 不含語音（`--no-default-features --features video`） | 沒有重量，上次 10.3 MB |
| 不含語音和影片（`--no-default-features`） | 沒有重量，上次 10.2 MB |

| 畫面 | 記憶體 | 上次的記憶體 | CPU，沒有操作 | 上次的 CPU，視窗有焦點 | 上次的 CPU，正在用別的程式 |
| --- | --- | --- | --- | --- | --- |
| 登入 | 65–68 MB | 76 MB | 0% | 0% | 0% |
| 首頁 | 94–102 MB | 115 MB | 0% | 0% | 0% |
| 語音群 | 109 MB | 108 MB | 約 6% | 5–9% | 0.1% |
| 語音群加系統設定、個人資料兩個視窗 | 137–149 MB | 118 MB | 約 11% | 約 9% | 0% |

- 這次每個畫面量了兩次，表中是範圍。
- 上次的記憶體是在螢幕鎖定時量的，這次螢幕沒有鎖，所以兩次不能完全直接比。多開兩個視窗時多了 19–31 MB，還沒查是因為這個，還是因為圖片變多。

- 語音群頁的 CPU 來自會動的表情圖和勳章：每次換格都重畫整個視窗，一秒約 10 次。現在只有視窗有焦點時才會為了動圖重畫。使用別的程式時動圖停住，有人說話、傳訊息時照樣更新，動圖也跟著跳到當時的那一格。App 的動圖在這時候會繼續動。
- 「有焦點」是第一輪在螢幕開著時量的 5–6%，和這一輪改之前在螢幕鎖定時量的 9%。「正在用別的程式」和記憶體是改之後在螢幕鎖定時量的，記憶體因此可能比平常少。
- 有焦點時要再降，得記住上一格的排版，只換會動的圖。取樣顯示一格的時間約三成在排版、三成在顯示卡、其餘是畫面內容。egui 沒有現成的功能，還沒做。
- 文字粗細：用同一段字和 Chrome 比較筆畫的總墨量。調整前少 12–15%（粗體少 8–11%），調整後黑字相差約 1%；深色底的白字原本少 22–26%，調整後少 12–14%。Windows 上的字改用字型內附的點陣字，看 [docs/windows.md](docs/windows.md#在-windows-上試的結果)。Linux 沒有調。
- 記憶體約一半是主視窗的畫面緩衝：Retina 螢幕上 2160×1440，五張，每張 12 MB。視窗越大用得越多。
- 和目前 Electron 版的比較還沒量。

## 順便發現的 App 問題

- 「混音」按鈕的提示用了 `mixing-on`、`mixing-off`，但語言檔裡沒有這兩個詞，所以畫面上會顯示代碼。這一版照樣顯示。
- 「更換主題」和「語音群應用」的背景圖寫成 `/channel/dialog_body_bg.svg`，但檔案在 `public/` 的最上層，所以不會顯示。這一版也一樣不顯示。

## 需要使用者決定的事

- 自動勿擾要不要做？App 現在標示「即將推出」，沒有可以照著做的行為。
