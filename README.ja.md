<h1 align="center">
  <img src="assets/icons/svg/app.svg" alt="WinRust:RE のロゴ" width="72" valign="middle"> WinRust:RE
</h1>

<p align="center">
  <img alt="Windows 10 / 11、x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-14b8a6?style=flat-square&logo=windows&logoColor=white&labelColor=0f172a">
  <img alt="Rust 2024 エディション" src="https://img.shields.io/badge/Rust-2024%20edition-14b8a6?style=flat-square&logo=rust&logoColor=white&labelColor=0f172a">
  <img alt="ライセンス: MIT または Apache-2.0" src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-14b8a6?style=flat-square&labelColor=0f172a">
  <a href="https://github.com/limeflash/winrust-re/releases/latest"><img alt="最新リリース" src="https://img.shields.io/github/v/release/limeflash/winrust-re?style=flat-square&label=release&color=14b8a6&labelColor=0f172a"></a>
  <a href="https://github.com/limeflash/winrust-re/releases"><img alt="全リリースのダウンロード数" src="https://img.shields.io/github/downloads/limeflash/winrust-re/total?style=flat-square&color=14b8a6&labelColor=0f172a"></a>
  <a href="https://github.com/limeflash/winrust-re/stargazers"><img alt="GitHub のスター" src="https://img.shields.io/github/stars/limeflash/winrust-re?style=flat-square&color=14b8a6&labelColor=0f172a"></a>
</p>

<p align="center">
  <sub><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · 日本語 · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a></sub>
</p>

<h2 align="center">Windows のデスクトップを、Rust で作り直す。</h2>

<p align="center">
  タスク バー、スタート、エクスプローラー、設定、タスク マネージャー、Windows Search を、GPU で描く小さなネイティブ プログラムとして作り直し、独自のターミナルと、任意で入れられる 6 つの Windows ツールも加えました。.NET も WebView も使いません。どのウィンドウも数十ミリ秒で開き、ライトでもダークでも同じデザインでそろい、インストーラーが変えたものはボタンひとつで元に戻ります。
</p>

<h3 align="center"><a href="https://github.com/limeflash/winrust-re/releases/latest"><ins>WinRust:RE をダウンロード</ins></a> &nbsp;·&nbsp; <a href="#インストール"><ins>インストール</ins></a> &nbsp;·&nbsp; <a href="#機能"><ins>ツアー →</ins></a></h3>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/hero-light.webp">
    <img src="docs/screenshots/hero.webp" width="960" alt="画面全体を覆う WinRust:RE のスタート。上に 3 つのデスクトップ、その下に検索欄、アプリのタブ、フォルダーを含むアプリのグリッド、最近使ったファイル、下端にバー">
  </picture>
</p>

<p align="center"><sub>このページの画像はすべて、プログラム自身がウィンドウを出さずにデモ データから描いたものです（<a href="scripts/readme-shots.py">scripts/readme-shots.py</a>）。GitHub のテーマに合わせて切り替わります。</sub></p>

<p align="center">WinRust のフォークとして始まり、今は独立したプロジェクトです。<a href="#winrustre-と-winrust">両者の関係 →</a></p>

> [!WARNING]
> WinRust:RE は Windows Search を無効にし、タスク バーを隠し、エクスプローラーに代わってシェルになることもできます。exe はコード署名されていないため、SmartScreen の警告が出ます。システムの保護が有効なら、インストール前に復元ポイントが作られ、アンインストールですべての変更が元に戻りますが、まずは予備の PC か仮想マシンで試してください。
>
> **ダウンロードは [GitHub Releases](https://github.com/limeflash/winrust-re/releases) からのみ。** WinRust:RE に公式サイトはありません。`winrust.com` は当プロジェクトとは無関係です。

## 機能

<table>
<tr>
<td width="50%" valign="middle">

### 画面いっぱいのスタート

Win キーを押すとスタートが画面を覆います。上にはデスクトップ、アプリ・ファイル・設定の検索、自分で作るアプリのタブ。アプリを別のアプリに重ねればフォルダーになります。

[ソース →](plugins/topbar/src/ui/start_panel.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/start-light.webp"><img src="docs/screenshots/start.webp" width="100%" alt="Craft というタブのアプリを選んでいるスタート。アプリのタイルのうち 8 つにチェック、上に検索欄と Done ボタン"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### コンパクトなスタートも

同じアプリ、タブ、検索を、バーの上のカードに。バーの設定のスイッチ 1 つで切り替わります。すべてのアプリの一覧には、どちらのサイズでも Windows のスタート メニューのフォルダーを残せます。

[ソース →](plugins/topbar/src/ui/start_panel/compact.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/start-compact-light.webp"><img src="docs/screenshots/start-compact.webp" width="100%" alt="バーの上のカードになったコンパクトなスタート。検索欄、アプリのタブ、フォルダーの混じったアプリの一覧、最近開いたファイル、アカウント"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 思いどおりのバー

Classic、Floating、Dock の形を選び、各モニターの下・左・右に置き、ピン留めボタンはドラッグで並べ替え。全画面の動画の上でも、端にポインターを置けばバーが出てきます。任意の Dynamic Island が、再生中のもの、時計、次のリマインダーを表示し、最大化したウィンドウの横では細い線にたたまれます。収まらないアプリはアイコンが小さくなり、それでも入らなければ「+N」にまとまります。アプリのボタンにファイルをドロップすると、そのアプリで開きます。並べてスナップしたウィンドウはアプリのプレビューからまとめて戻せ、バーの右クリック メニューの中身も選べます。バーの設定は、スイッチで何が変わるかをその場の絵で見せ、名前でどの設定も探せ、ページごとに初期値へ戻せます。戻したあとの取り消しもできます。

[ソース →](plugins/topbar)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/bar-light.webp"><img src="docs/screenshots/bar.webp" width="100%" alt="バーの設定の What to show ページ。左にアイコン付きのセクション、上にタブ、アイコンをクリックで切り替えられるバーの見本、検索・タスク ビュー・PC の負荷のスイッチ"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### ガラスのバー

オンにすると、バー越しにぼかしたデスクトップが見えます。濃さは 3 段階、ドックのアイコンは 4 サイズ、ポインターの下でアイコンが持ち上がり、検索欄も選べます。リモート セッション中、Windows の透明効果がオフのとき、設定すればバッテリー使用中も不透明になります。

[ソース →](plugins/topbar/src/glass.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/glass-light.webp"><img src="docs/screenshots/glass.webp" width="100%" alt="海の壁紙の上のガラスのドックと、バーの設定の Glass ページ。ドックの見本、ガラスのスイッチ、濃さ、色合い、光る縁、バッテリー時のぼかしオフ"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### クイック設定

Wi-Fi、Bluetooth、夜間モード、音量、再生中のメディア、バッテリーがバーからワンクリック。タイルをドラッグして好きな場所に置けば、その順番を覚えています。Bluetooth には各デバイスの電池残量が見える専用ページがあり、VPN、夜間モードの強さ、音量ミキサーもここにあります。

[ソース →](plugins/topbar/src/ui/quick_popup.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/quick-light.webp"><img src="docs/screenshots/quick.webp" width="100%" alt="バーの右端の上にあるクイック設定。Dark style のタイルが持ち上げられて 2 番目の位置へ運ばれ、ほかのタイルは暗くなっている"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 時計の横のカレンダー

Google、iCloud、Outlook のカレンダーや任意の .ics フィードの iCal アドレスを貼ると、その日の予定がリマインダーと並びます。読み取り専用で、アドレスは暗号化して PC に保存します。

[ソース →](plugins/topbar/src/calendars.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/calendar-light.webp"><img src="docs/screenshots/calendar.webp" width="100%" alt="時計の上のカレンダー パネル。日付に印の付いた月、仕事と家族のカレンダーの今日の予定、リマインダーの入力欄"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### クリップボードの履歴

エクスプローラーがシェルでないとき、Win+V でテキスト、リンク、コード、画像が最大 25 件開きます。残したいものはピン留めし、クリックで貼り付け。内容はメモリ上だけに置き、プログラムが非公開と指定したコピーは取りません。

[ソース →](plugins/topbar/src/ui/clip_panel.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/clipboard-light.webp"><img src="docs/screenshots/clipboard.webp" width="100%" alt="3 件が並ぶクリップボードのカード。リンク、1920×1080 の画像、メモと Clear all ボタン"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### ブロックで答えるターミナル

コマンドはフォルダー、ブランチ、終了コード、「Did you mean」の提案付きのブロックで返ります。ウィンドウをペインに分割し、出力を検索し、どの操作もコマンド パレット（Ctrl+Shift+P）から。

[ソース →](plugins/rust-term)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/terminal-light.webp"><img src="docs/screenshots/terminal.webp" width="100%" alt="2 つのペインに分割したターミナル。左は git status、警告 1 件の cargo ビルド、Did you mean cargo test の提案が出た失敗コマンドのブロック、右は自分のペインで動く htop"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### ファイル マネージャー

タブとプレビュー ペインで閲覧し、.zip はフォルダーのように開けます。小さなファイル数千個のコピーはエクスプローラーのエンジンの約 7 倍の速さ。名前変更・コピー・移動で、確認なしに別のファイルが上書きされることはありません。デスクトップの描画も担えます。ピン留めしたフォルダーは、サイドバーの独立したグループに並びます。

[数値 →](#数値)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-light.webp"><img src="docs/screenshots/explorer.webp" width="100%" alt="ピクチャ フォルダーを開いたファイル マネージャー。左にドライブと空き容量、右に選んだ写真のプレビュー"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 検索と元に戻す

検索はバックグラウンドで実行され、* と ? が使え、このフォルダー、そのドライブ、PC 全体から探せます。Ctrl+Z と Ctrl+Y で、名前変更、移動、コピー、ごみ箱への削除を元に戻し、やり直せます。

[ソース →](plugins/rust-explorer)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-search-light.webp"><img src="docs/screenshots/explorer-search.webp" width="100%" alt="ファイル マネージャーの検索結果と、その上の This folder・Drive C:・This PC の切り替え"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 一時停止できるコピー

コピー中のファイル、速度、残り時間、待ち行列が見え、一時停止とキャンセルもできます。失敗したファイルは理由とともに残り、「再試行」は届かなかったものだけをコピーします。

[ソース →](plugins/rust-explorer/src/fm/jobview.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-copy-light.webp"><img src="docs/screenshots/explorer-copy.webp" width="100%" alt="フォルダーをコピー中のファイル マネージャー。下のパネルに現在のファイル、684 個中 315 個、速度、残り時間、Pause と Cancel のボタン"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 設定

解像度、拡大率、明るさ、HDR、サウンド デバイスの切り替えとアプリごとの音量、Wi-Fi への接続、そして接続前にコードを照合する Bluetooth のペアリング。解像度や拡大率の変更は、確定しなければ 15 秒で元に戻ります。多くのページはワンクリックで Windows の初期値に戻せ、取り消しもできます。

[ソース →](plugins/rust-settings)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/settings-light.webp"><img src="docs/screenshots/settings.webp" width="100%" alt="設定の Bluetooth ページ。左にセクション、上に Network と Bluetooth のタブ、ヘッドホン・マウス・キーボードのカード、うち 2 つにバッテリー残量"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 自分のショートカット

WinRust のショートカットを 1 つのページで変更、オフ、元に戻すことができます。Windows に必要な組み合わせや使用中の組み合わせは、理由を示して受け付けません。

[ソース →](common/src/keys.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/shortcuts-light.webp"><img src="docs/screenshots/shortcuts.webp" width="100%" alt="設定の Shortcuts ページ。操作の一覧と、それぞれのキーの組み合わせと Change ボタン"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### ライブ壁紙

自分の動画をデスクトップ アイコンの後ろに、ディスプレイごとに再生します。全画面のウィンドウの下、ロック画面、バッテリー節約中は止まります。Wallpaper Engine があれば、その壁紙もここで選べます。

[ソース →](plugins/rs-wallpaper)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/wallpapers-light.webp"><img src="docs/screenshots/wallpapers.webp" width="100%" alt="設定の Personalization ページ。ディスプレイ 1 でライブ壁紙 Northern lights over the bay を再生中。下にサイズ、音量、速度"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### セキュリティを 1 ページで

Windows セキュリティの報告、Defender のクイック・フル・フォルダー スキャン、脅威の履歴、検疫からの復元。このページが保護をオフにすることはありません。

[ソース →](plugins/rust-settings/src/security.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/security-light.webp"><img src="docs/screenshots/security.webp" width="100%" alt="設定の Security ページ。Protected、ウイルス対策・ファイアウォール・リアルタイム保護がオン、クイック・フル・フォルダーのスキャン ボタン"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### タスク マネージャー

アプリごとにまとめたプロセスと CPU・メモリ・ディスク・ネットワーク・GPU、ツリーごとの終了、そしてどのスタートアップ アプリが起動を何秒遅らせたか。ウィンドウを持つプログラムが先に並び、一覧の上にポインターがある間は順序が変わりません。Ctrl+Shift+Esc で開きます。優先度ルールを作ると、そのプログラムは毎回、設定した優先度で起動します。

[ソース →](plugins/rtaskmgr-win32)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/taskmgr-light.webp"><img src="docs/screenshots/taskmgr.webp" width="100%" alt="タスク マネージャーのプロセス ページ。アプリごとの CPU・メモリ・ディスク・ネットワーク・GPU 使用量と、一覧の上に署名のないプロセスの警告"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### スピード

ゲームか仕事のプロファイルに切り替えると、不要なバックグラウンド サービスが止まり、戻せばまた起動します。どの調整もオプトインで、アンインストールで元に戻ります。

[Windows への変更点 →](#windows-への変更点)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/taskmgr-speed-light.webp"><img src="docs/screenshots/taskmgr-speed.webp" width="100%" alt="タスク マネージャーのスピード ページ。Normal・Game・Work のプロファイル、Clear cache ボタン付きのメモリ バー、それぞれにスイッチのある調整の一覧"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Windows ツール、作り直し

メモ帳、電卓、イベント ビューアー、デバイス マネージャー、レジストリ エディター、ディスクの管理。どれも任意で、Windows 標準のものの代わりに開きます。1 つ削除すれば Windows 標準のものが戻ります。

[Windows への変更点 →](#windows-への変更点)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/events-light.webp"><img src="docs/screenshots/events.webp" width="100%" alt="System ログを開いたイベント ビューアー。左にログとエラー数、中央に日ごとにまとめたイベント（Windows Search サービスのエラーを選択）、右にその詳細"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### スクリーンショットと録画

Win+Shift+S で領域・ウィンドウ・画面全体を切り取り、Win+Shift+R で MP4 に録画、マイクの音も入れられます。選択の枠が録画に写り込むことはありません。撮る前に領域へペン、枠、矢印、ぼかしを入れたり、ウィンドウの手前に固定したり、中の文字をコピーしたりできます。

[ソース →](plugins/topbar/src/snip.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/capture-light.webp"><img src="docs/screenshots/capture.webp" width="100%" alt="暗くしたデスクトップの上のスクリーンショット選択。選んだ領域とそのサイズ、赤い枠・黄色い矢印・青い線・ぼかしの書き込み、上に Region・Window・Full screen、選択の横に Copy と Done"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 好みのスクリーンショット

キー、クリップボードかファイルか両方、フォルダー、ファイル名のテンプレート、PNG・JPG・WebP を選べます。自分のサーバーへのアップロードも設定でき、初期状態はオフです。

[ソース →](plugins/topbar/src/ui/settings_panel/shot_page.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/shot-settings-light.webp"><img src="docs/screenshots/shot-settings.webp" width="100%" alt="バー設定の Screenshots ページ。撮影キー、保存先、フォルダー、名前のテンプレート"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### WinRust Disk

ドライブを何が占めているかを四角形のマップで表示。NTFS のマスター ファイル テーブルから直接、数秒で読み取ります。不要なものは削除でき、システム フォルダーは拒否されます。

[ソース →](plugins/winrust-disk)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/disk-light.webp"><img src="docs/screenshots/disk.webp" width="100%" alt="ドライブ C を種類ごとに色分けしたフォルダーのツリーマップで表示する WinRust Disk。右に合計と大きなフォルダーの一覧"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### ディスクの管理

ディスクとボリュームを縮尺どおりに表示。サイズ変更、新しいボリューム、ドライブ文字、ラベル、フォーマットができます。Windows が動いているボリュームはロックされ、削除やサイズ変更ではドライブ文字の入力を求められます。

[ソース →](plugins/rs-diskmgmt)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/diskmgmt-light.webp"><img src="docs/screenshots/diskmgmt.webp" width="100%" alt="縮尺どおりに描いた 2 台のディスク。ボリュームは色分けの帯で、その下に空き容量付きのボリューム一覧、右に選択中の Data (D:) と Extend・Resize・Change letter・Change label・Format・Delete volume"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### フォト ビューアー

画像は約 47 ミリ秒で開きます。ウィンドウを作っている間にデコードが進むからです。フィルム ストリップ、詳細、「壁紙に設定」も。

[ソース →](plugins/photoview)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/photos-light.webp"><img src="docs/screenshots/photos.webp" width="100%" alt="光る抽象的な壁紙を表示したフォト ビューアー。下にフィルム ストリップ、右にサイズ、色、Set as wallpaper ボタン"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### ビデオ プレーヤー

Windows 自身のコーデックで動く小さなプレーヤー: シーク時のプレビュー、字幕、再生速度、フォルダーからのキュー、ミニ プレーヤー。HEVC と AV1 には Store の拡張機能が必要です。オプションの mpv エンジンを予定しています。

[ソース →](plugins/videoview)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/video-light.webp"><img src="docs/screenshots/video.webp" width="100%" alt="一時停止中のビデオ プレーヤー。字幕付きのオーロラの映像、下にチャプター付きのシーク バーとボタン、右にフォルダーの 5 本の動画のキュー"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### 元に戻せるインストーラー

使いたいプログラムをオンにするだけ。それぞれのライブ プレビュー付きで、5 つの言語から選べます。Remove all で Windows は元どおり、保存した値もすべて戻ります。Update は、インストール済みのすべて、または選んだモジュールだけを更新します。

[インストール →](#インストール)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/installer-light.webp"><img src="docs/screenshots/installer.webp" width="100%" alt="Windows ツールのグループを表示したインストーラー。左にスイッチ付きの rs-notepad・rs-calc・rs-regedit・rs-events・rs-devices・rs-diskmgmt、右にメモ帳のプレビュー、下に Remove all・Update・Install ボタン"></picture>
</td>
</tr>
</table>

**Windows ツール**（インストーラーの「Windows tools」グループ。オンにするまで入りません）:

- **メモ帳**（rs-notepad）: タブ、検索と置換、行へ移動、読み込んだエンコードのまま保存、50 MB のファイルを 0.5 秒で開き、未保存のタブは下書きとして保持。
- **電卓**（rs-calc）: 標準・関数・プログラマー・単位変換、64 桁の 10 進演算なので 0.1 + 0.2 は 0.3。
- **イベント ビューアー**（rs-events）: Windows のすべてのログ、フィルター、イベントの詳細。System の最初の行は数ミリ秒で表示。
- **デバイス マネージャー**（rs-devices）: デバイスのツリー、プロパティ、有効化・無効化・削除、ドライバー操作。Windows に必要なデバイスは無効化も削除もできません。
- **レジストリ エディター**（rs-regedit）: すべての値の型に対応するエディター、検索、.reg のインポートとエクスポート。削除・名前変更・インポートの前に必ずバックアップを取り、Backups ページから戻せます。管理者権限がなければ変更できるのは HKEY_CURRENT_USER だけです。
- **ディスクの管理**（rs-diskmgmt）: ディスクとボリュームをマップで表示。サイズ変更、新しいボリューム、削除、ドライブ文字、ラベル、フォーマット。Windows が動いているボリュームとシステム パーティションはロックされ、削除とサイズ変更ではドライブ文字の入力を求められます。

**ほかにも入っているもの:**

- **ミリ秒の検索**: Alt+Space で、すべての NTFS ドライブをマスター ファイル テーブルから検索。変更ジャーナルで常に最新です。検索結果は右クリック メニューでピン留めすると先頭に並びます。設定の Search ページで、検索から外すフォルダーを指定できます。`*.mp3` で拡張子から探せ、Win+R はアプリ名でも起動します。
- **通知とカレンダー**: カレンダーの上に通知センター。WinRust 自身の通知とトレイ アイコンのバルーンを表示し、応答不可モードもあります。カレンダーのどの日にもリマインダーを追加でき、期限になるとバーが知らせます。
- **バーの上で**: 実行中のアプリの下のマーク（色はアプリごと）、プログラムがアイコンに付けるバッジ、Discord の未読数、アプリが注意を求めるときの点、負荷の横のネットワーク速度と、オンにすれば GPU（それぞれ詳細カード付き）。
- **絵文字と記号**: Win+. または Win+; で、スキン トーン、記号、検索、最近使ったものを備えたピッカーが開き、入力中のウィンドウに挿入します。エクスプローラーは不要です。
- **ウィンドウを手元に**: すべてのウィンドウをライブ表示するタスク ビュー、Alt+Tab、バーのボタンのジャンプ リストとプレビュー、Win+X、Win+1..9、エクスプローラーなしでは Win+矢印、Win+M、Win+Home。ウィンドウを画面の端や角へドラッグすると、置かれる場所が表示されます。
- **独自のショートカット**: Win+T または Ctrl+Alt+T でターミナル（ファイル マネージャーの「ターミナルで開く」も同じ）、Ctrl+Alt+W で開いているウィンドウを並べ、ファイル マネージャーの ` でそのフォルダーのターミナルが開きます。エクスプローラーなしではタッチパッドの 3 本指で検索、デスクトップ表示、ウィンドウの切り替え。
- **自分好みの見た目**: ライト・ダーク・自動、5 つのアクセントか任意の色、バーの不透明度とサイズ、自動的に隠す、見た目をまるごと保存するテンプレート、アニメーションはフル・控えめ・オフ、5 言語をその場で切り替え、すべてのプログラムとバー上の Windows ツールに独自のアイコン。
- **署名付きの更新**: スケジュール タスクがこのリポジトリのリリースを確認し、ed25519 で署名されたマニフェストと各ファイルの SHA-256 を検証し、古いビルドは決して入れません。
- **エクスプローラーなしのシェル**: rs-shell がセッション（デスクトップ、スタートアップ、サインイン）を保ち、reshell が Win+D・Win+E・Win+I を動かし、バーが落ちたらタスク バーを戻してバーを起動し直します。
- **掃除の道具**: rs-du はキャッシュを 30 日間の検疫付きで片づけます。コマンド ラインでは debloat がテレメトリ・Copilot・Recall・広告をオフに（元に戻せます）、purge が同梱の Store アプリを削除します（元に戻せません。まず一覧を表示）。

---

## インストール

1. [最新リリース](https://github.com/limeflash/winrust-re/releases/latest)から `WinRust.exe` をダウンロード（Windows 10 または 11、x64）するか、[自分でビルド](#ビルド)します。
2. 管理者として実行します。署名のない exe なので SmartScreen が警告します: **詳細情報 → 実行**。
3. ウィンドウは推奨プログラムがオンの状態で開きます: バー、検索、タスク マネージャー、設定、ターミナル、WinRust Disk、フォト ビューアー、ビデオ プレーヤー。エクスプローラーはそのまま残ります。rust-explorer をシェルにしたいならオンに、要らないものはオフにして **Install** を押します。コンポーネントは正しい順に入り、1 つが失敗してもほかは止まらず、最後のページにそれぞれの結果が並びます。Windows ツール（メモ帳、電卓ほか）は専用のグループにあり、オンにするまで入りません。

UAC が別の管理者のパスワードを求めても、ユーザーごとの設定はサインイン中のユーザーに入ります。それが誰か判断できないときは、何も変えずに止まります。

**更新。** スケジュール タスク `WinRust-update` が起動時と 1 日 1 回新しいリリースを確認します。実行中のプログラムは次回の起動時に新しいバージョンに切り替わります。止めるには `plugin-launcher autoupdate off` を実行（`on` で戻ります。選択は `HKLM\...\Uninstall\WinRust\AutoUpdate` に保存され、再インストールしても残ります）、手動で更新するには新しい `WinRust.exe` を実行して **Update** を押します。ログ: `%ProgramData%\plugin-launcher\install.log`。

**削除。** インストーラーの **Remove all**、または **設定 → アプリ → インストールされているアプリ → WinRust → アンインストール** で、Windows Search、タスク バー、エクスプローラー、サービスが戻ります。1 つだけなら `plugin-launcher uninstall <名前>`。タスク バーもデスクトップもなくなったら: Ctrl+Alt+Del → タスク マネージャー → 新しいタスクの実行 → `explorer.exe`、それからインストーラーを実行して Remove all を押します。

### Windows への変更点

| コンポーネント | 変更内容 |
|---|---|
| rust-search | Windows Search サービスを無効にし、SearchHost.exe をブロックし、タスク バーの検索ボックスを隠す |
| rtaskmgr | `taskmgr.exe` をこれにリダイレクト（システム ファイルはそのまま）。rs-du を入れる。スピード ページのスイッチはオプトインで、アンインストールで戻る |
| topbar | 標準のタスク バーを隠す。reshell、rs-du、任意の PowerShell プロファイル ブロック（`zoxide`、`rg`、`eza`、`bat`、なければ何もしない）を入れる |
| rust-explorer | フォルダーがこれで開く。エクスプローラーはシェルでなくなる（バーが失敗すれば戻る）。新規インストールでは、値をバックアップできる場合に InventorySvc、DoSvc と svchost の分割しきい値を調整。topbar が必要 |
| 設定、ターミナル、Disk、フォト ビューアー、ビデオ プレーヤー | 自分のファイルとスタートのショートカットだけ。ビューアーとプレーヤーは「プログラムから開く」にも登録。ライブ壁紙を選んでいる間は、そのプレーヤーがサインイン時に起動 |
| Windows ツール: メモ帳、電卓、レジストリ エディター、イベント ビューアー、デバイス マネージャー、ディスクの管理（任意） | それぞれ専用のフォルダーとスタートのショートカット。`notepad.exe`、`calc.exe`、`regedit.exe`、`eventvwr.exe` をこれらにリダイレクト（システム ファイルはそのまま）。イベント ビューアー、デバイス マネージャー、ディスクの管理は `.msc` からも開きます。そのうち 1 つでも入っている間は、小さな rs-mmc が `mmc.exe` の代わりに動き、ほかのコンソールは本物に渡します。リダイレクトは新しい exe を 1 度起動できてから書き込み、アンインストールで以前の値に戻します |
| debloat（コマンド ライン） | サービスとポリシー。元の値を保存し、アンインストールで戻す |
| purge（コマンド ライン） | **元に戻せません。** 同梱アプリを全ユーザーとイメージから削除。`purge.exe` だけなら一覧を表示するのみ |

元の値は `HKLM\SOFTWARE\plugin-launcher\<コンポーネント>` に保存されます。システム ファイルは迂回するだけで、削除はしません。

---

## 仕組み

1. **すべてのプログラムに共通の描画層。** `ui/`（`winrust-ui`）は自前です。Direct2D と DirectWrite、バーとパネルには DirectComposition、スナップ レイアウト対応の独自のウィンドウ枠、ウィンドウなしでテストできるロジックを持つウィジェット。
2. **テストできる画像。** どのウィンドウもウィンドウなしで PNG に描け（`--render`）、両テーマで全状態を回り（`--render-all`）、実際の描画経路と照合し（`--selftest`）、フレームを計測します（`--bench`）。
3. **エクスプローラーなしのシェル。** rust-explorer がシェルのときは `rs-shell` がセッションを保ちます。エクスプローラーの下でしか開かない Windows のページには、開いている間だけ通常の権限でエクスプローラーを貸し出します。
4. **起動するものは通常の権限で。** バーが昇格して動いていても、起動するものにはセッション自身のトークンを渡すので、アプリが管理者権限を受け継ぐことはありません。
5. **ポーリングではなくイベント。** バーはタイマーでウィンドウを数えるのではなくウィンドウのイベントを追い、フォルダーの変更は通知で受け取り、何も変わらなければ何も描きません。
6. **すべて元に戻せる。** 元の値は変更前に保存され、アンインストールで戻ります。バーが落ちれば reshell がタスク バーを戻します。

```mermaid
flowchart LR
  installer["WinRust.exe<br/>インストーラー · 更新 · 元に戻す"]
  subgraph shell["シェル"]
    bar["topbar<br/>バー · スタート · パネル"]
    rsshell["rs-shell<br/>セッション維持"]
    reshell["reshell<br/>ホットキー · 監視"]
    explorer["rust-explorer<br/>ファイル · デスクトップ"]
  end
  subgraph apps["アプリ"]
    term["rs-term<br/>ターミナル"]
    settings["rust-settings"]
    taskmgr["rtaskmgr"]
    search["rust-search"]
    disk["WinRust Disk"]
    photos["フォト ビューアー"]
    video["ビデオ プレーヤー"]
    tools["Windows ツール<br/>メモ帳 · 電卓 · イベント<br/>デバイス · レジストリ · ディスク"]
  end
  ui[("winrust-ui<br/>Direct2D · DirectComposition · ウィジェット")]
  installer -- "インストールし、元の値を保存" --> shell
  installer --> apps
  reshell -- "タスク バーを戻す" --> bar
  rsshell -- "デスクトップを保ち、エクスプローラーを貸す" --> explorer
  shell --> ui
  apps --> ui
```

## 数値

1 台のマシン（Windows 11、Ryzen ノート、NTFS の SSD）での計測です。桁の目安であり、厳密な実験値ではありません。

| 項目 | Windows | WinRust:RE | |
|---|---|---|---|
| C: 全体からファイルを探す（rust-search と、1 フォルダーへの `dir /s`） | 8,340 ms | 45 ms | **185 倍速い** |
| 小さなファイル 5,000 個、約 160 MB のコピー（独自のコピー機能と IFileOperation） | 16.3 秒 | 2.3 秒 | **7 倍速い** |
| 同じファイルを ZIP に圧縮（`Compress-Archive` と比較） | 48.4 秒 | 0.75 秒 | **64 倍速い** |
| 1 GB のファイル 1 個のコピー | 0.58 秒 | 0.60 秒 | 同じ |
| ファイル マネージャーの exe | 3,280 KB（explorer.exe） | 2,512 KB | 23% 小さい |
| タスク マネージャーの exe | 5,791 KB（Taskmgr.exe） | 2,020 KB | 65% 小さい |

検索は用意済みの MFT インデックス（メモリ約 50 MB）を読み、`dir` はディスクをたどります。コピーと ZIP の数値は `cargo test -p rust-explorer --release bench -- --ignored` によるものです。

---

## 開発者向け

```
src/          インストーラー（plugin-launcher.exe、リリースでは WinRust.exe）: PLUGINS 表、install/、update/、ui/
common/       winrust-common: 言語（t!/tf!）、スタイルとパレット、レジストリ、プロセス、MFT リーダー
ui/           winrust-ui: ウィンドウ ホスト、Direct2D/DirectComposition レンダラー、ウィジェット、--render/--selftest/--bench
plugins/      プログラムごとのクレート: topbar、rust-explorer、rs-shell、rust-settings、rs-wallpaper、rtaskmgr-win32、winrust-disk、photoview、
              videoview、rust-term、rust-search（独自のワークスペース）、rs-du、debloat、purge、
              rs-notepad、rs-calc、rs-events、rs-devices、rs-regedit、rs-diskmgmt、rs-mmc（Windows ツール）
ReShell/      reshell: デスクトップのホットキーとバーの監視
scripts/      ビルド、プラグイン 1 つの更新、リリース、アイコン、README の画像
```

### ビルド

Windows x64、MSVC ツールチェーンの Rust 1.100 以降。

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1   # プラグイン -> payload\ -> target\release\plugin-launcher.exe
cargo test --workspace --release                                   # さらに: cd plugins\rust-search; cargo test --release
```

`build-plugins.ps1` はプラグインだけをビルドし、`update-plugin.ps1 <プラグイン>` は 1 つを再ビルドして入れ直し、`user-mode.ps1` は管理者なしでエクスプローラーの上にシェルの部品を動かし、`readme-shots.py` はこのページの画像を描きます。

### 実行せずにウィンドウを見る

```powershell
target\release\topbar.exe --render-panel out.png start state=picker scale=1.5
target\release\rs-term.exe --render out.png state=blocks light
target\release\rtaskmgr-win32.exe --render-all shots\        # 全状態、ダークとライト、1x と 1.5x
```

### コマンド ライン（管理者）

```
plugin-launcher list
plugin-launcher install <プラグイン>... --yes     (または `all`。--yes がなければ警告を表示するだけ)
plugin-launcher install <プラグイン>... --dry-run --json   (install が行う内容を順に JSON で出力。何も変更しない。両方のフラグが必要)
plugin-launcher uninstall <プラグイン>
plugin-launcher rollback --yes                (すべて削除)
plugin-launcher autoupdate                    (今すぐ更新を 1 回確認)
plugin-launcher autoupdate now                (自動更新がオフでも確認。インストール前に尋ねます)
plugin-launcher autoupdate on|off            (自動更新のスイッチ)
```

プラグインの追加: `plugins/` にクレート、`payload.txt` に 1 行、元の値を先に保存する install/uninstall の組を `src/install/` に、そして `PLUGINS` に項目を 1 つ。

---

## WinRust:RE と WinRust

WinRust:RE は 2026 年 11 月に [WinRust](https://github.com/HuhDept/WinRust) のフォークとして始まりました。今は独立したプロジェクトです。

| | |
|---|---|
| **コード** | Rust で約 280,000 行。フォーク時は 45,000 行で、その半分以上はもう残っていません。 |
| **デザイン** | すべてのウィンドウに共通する独自の見た目と、独自の描画レイヤー。 |
| **方針** | ロードマップ、コードの構成、リリース、バージョン番号はすべて独自です。 |
| **ライセンスと規則** | このリポジトリにあるとおり、[MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) です。WinRust がライセンス、声明、規則を変えても、こちらは変わりません。 |

私たちに合うアイデアや修正は取り入れ、コードに記しています。WinRust:RE の不具合やアイデアは[こちらの issues](https://github.com/limeflash/winrust-re/issues) へ。

## クレジット

WinRust:RE は Lemxy と HuhDept の [WinRust](https://github.com/HuhDept/WinRust) から生まれました。インストーラーの土台、rust-search、ファイルのコピー機能、初期のシステム周りの作業の多くは、そのプロジェクトと[コントリビューター](CONTRIBUTORS.md)によるものです。ありがとうございます。

## ライセンス

[MIT](LICENSE-MIT) または [Apache-2.0](LICENSE-APACHE) のいずれかを選べます。
