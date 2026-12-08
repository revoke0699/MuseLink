<p align="center">
  <img src="assets/muselink-logo.png" alt="MuseLink アプリアイコン" width="128">
</p>

<h1 align="center">MuseLink — Muse 向けリモート・マルチデバイスコネクタ</h1>

<p align="center">
  ネットワークを越えて Muse を複数の Windows・Linux・macOS コンピューターへ安全に接続：公開範囲に応じて Tailnet プライベートまたは暗号化 HTTPS エンドポイントを選べ、デバイス名指定・複数 Muse の個別トークン＆ツリー型権限管理・OS ハンドル検証ファイル操作に加え、Windows 書き込み制限付きサンドボックス、帯域外で完全分離されたクロスデバイス リモート承認コンソール（独立 PIN 対応）、メモリ限定の期限付き自動承認を備えています。
</p>

<p align="center">
  <a href="README.md">简体中文</a> · <a href="README.en.md">English</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a> ·
  <a href="https://github.com/Aenvo/MuseLink/releases/latest">最新版をダウンロード</a> ·
  <a href="#クイックスタート">クイックスタート</a> · <a href="#ソースからビルド">ソースからビルド</a> ·
  <a href="CHANGELOG.ja.md">変更履歴</a>
</p>

<p align="center">
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-0078D4">
  <img alt="Linux x64" src="https://img.shields.io/badge/Linux-x64-FCC624?logo=linux&amp;logoColor=black">
  <img alt="macOS Universal" src="https://img.shields.io/badge/macOS-Universal-181717?logo=apple&amp;logoColor=white">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&amp;logoColor=white">
  <a href="./LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/License-MIT-green"></a>
</p>

![MuseLink の概要ページ。接続状態、接続エンドポイント、ファイルアクティビティを表示](assets/readme/ja/overview.png)

## 主な特長

- **どこからでもリモート接続、公開範囲で選べる**：固定グローバル IP や複雑なポート開放は不要。暗号化 HTTPS エンドポイントは 3 方式——Tailscale Funnel（既定、インターネットから到達可能、トークン認証）、Tailscale Serve（Tailnet 内限定、エンドポイントが公開網に出ない）、独自ドメインの Cloudflare 名前付きトンネル（インターネットから到達可能、トークン認証）。エンドポイントをインターネットに公開したくない場合は Serve を選んでください。2 つの Tailscale 方式が誤って切り替わることはありません：Serve モードは公開中の Funnel を引き継がず、Funnel モードは既存の Serve 設定を自動で公開に昇格させません。
- **マルチデバイスを名前で指定**：自宅のデスクトップ、仕事用ノート PC、Mac、Linux ホストをまとめて接続可能。デバイスごとに独立した名前とコネクタを持ち、デバイス名で正確に指定でき、別デバイスへ誤って切り替わりません（名前変更の確認同期にも対応）。
- **複数 Muse の個別トークンとツリー型権限絞り込み**：1 台の PC で複数の Muse ごとに独立した専用トークン（SHA-256 ハッシュのみ保存）を発行し、操作スイッチと許可済みフォルダー／サブフォルダーツリーを個別に制限。個別の有効化・ローテーション・取り消し、Muse 名自動同期、AI が変更できない Muse メモでの承認・監査確認に対応します。
- **細かな権限管理と高速ファイル転送**：指定フォルダーまたはローカル固定ドライブ単位で許可範囲を設定。認証情報やシステムパスの既定保護、OS ハンドル検証、高速インデックス検索、大容量ファイルのチャンク読み取り・生バイナリ直接転送に対応します。
- **サンドボックス実行・クロスデバイス リモート承認・帯域外ゼロトラスト分離（Windows）**：既定ではオフ。有効にするとワークスペース固有 SID の書き込み制限付きサンドボックス内でプロジェクトコマンドを実行でき、さらに帯域外で完全分離されたクロスデバイス リモート承認コンソール（`/approval`、既定 404）を有効化して、スマホや別 PC のブラウザーからリアルタイム承認・独立高リスク確認 PIN・メモリ限定の段階別自動承認・L1 トークン緊急無効化が行えます。Muse トークンと承認セッションは厳格に分離されており、AI がプロンプトインジェクションを受けても自己承認や許可フォルダー拡大はできません。

## 画面プレビュー

右下の設定ガイドに沿って、ファイルアクセス権限の設定、接続エンドポイントの準備、Muse への接続、初回テストを順に進められます。後から「接続」で公開範囲に応じたエンドポイント切替や複数 Muse の個別トークンを管理し、「ファイル権限」でフォルダー許可・コマンドサンドボックス・クロスデバイス リモート承認・期限付き自動承認を調整できます。

<table>
  <tr>
    <td width="33%" align="center">
      <a href="assets/readme/ja/setup-guide.png"><img src="assets/readme/ja/setup-guide.png" alt="公開範囲で選べる接続タブ。Tailscale Serve プライベート接続とカスタム HTTPS ポートを表示"></a><br>
      <sub>接続方式 · Tailnet 限定 Serve / Funnel 切替</sub>
    </td>
    <td width="33%" align="center">
      <a href="assets/readme/ja/file-access.png"><img src="assets/readme/ja/file-access.png" alt="ファイル権限タブのクロスデバイス リモート承認設定。通知ルーティング、高リスク確認パスワード、登録済み端末一覧を表示"></a><br>
      <sub>クロスデバイス設定 · 通知先・PIN・登録済み端末</sub>
    </td>
    <td width="33%" align="center">
      <a href="assets/readme/ja/timed-grant-dialog.png"><img src="assets/readme/ja/timed-grant-dialog.png" alt="段階別・期限付き自動承認の確認ダイアログ。サンドボックス内／完全許可の切替、期限プリセット、構造化リスク説明を表示"></a><br>
      <sub>期限付き自動承認 · 段階別リスク確認とメモリ限定適用</sub>
    </td>
  </tr>
  <tr>
    <td width="33%" align="center">
      <a href="assets/readme/ja/multi-tokens.png"><img src="assets/readme/ja/multi-tokens.png" alt="接続タブの複数 Muse 専用トークン一覧。Muse 名自動同期、メモ、初回接続待ち状態を表示"></a><br>
      <sub>複数 Muse 管理 · 個別トークンと名前同期</sub>
    </td>
    <td width="33%" align="center">
      <a href="assets/readme/ja/token-editor.png"><img src="assets/readme/ja/token-editor.png" alt="Muse トークン編集ダイアログ。操作スイッチとツリー型フォルダー選択を表示"></a><br>
      <sub>権限の絞り込み · 操作スイッチとフォルダーツリー</sub>
    </td>
    <td width="33%" align="center">
      <a href="assets/readme/ja/approval-dialog.png"><img src="assets/readme/ja/approval-dialog.png" alt="ローカルコマンド承認ダイアログ。呼び出し元 Muse 確認、クリック可能な対象フォルダー、コマンドコピー、3 分カウントダウンを表示"></a><br>
      <sub>ローカル承認 · 呼び出し元 Muse 確認と 3 分タイマー</sub>
    </td>
  </tr>
</table>

### クロスデバイス リモート承認コンソール（独立 Web 画面）

スマホや別 PC に専用アプリをインストールする必要はありません。ブラウザーで対象 PC の `/approval` を開いて 3 分間有効なワンタイムペアリングコードを入力するだけで、リアルタイム承認・期限付き自動承認・L1 緊急無効化が行えます：

<table>
  <tr>
    <td width="50%" align="center">
      <a href="assets/readme/ja/web-approval-login.png"><img src="assets/readme/ja/web-approval-login.png" alt="リモート承認コンソールのペアリングログイン画面。3 分ワンタイムコード入力、端末名、帯域外セキュリティ分離の説明を表示"></a><br>
      <sub>ペアリング画面 · 3 分ワンタイムコードと帯域外分離</sub>
    </td>
    <td width="50%" align="center">
      <a href="assets/readme/ja/web-approval-console.png"><img src="assets/readme/ja/web-approval-console.png" alt="リモート承認コンソール本画面。高リスクコマンドの PIN 確認、自動実行スイッチ、L1 トークン緊急無効化、ページ分割された直近の実行履歴を表示"></a><br>
      <sub>承認コンソール · リアルタイム承認・PIN・L1 停止・ページ履歴</sub>
    </td>
  </tr>
</table>

上記のスクリーンショットはすべて MuseLink `v0.5.0` の画面イメージです。デバイス名・フォルダー・URL・トークン・統計はいずれも仮想デモデータであり、実環境のデータは一切含みません。

## 主な機能

| 機能 | できること |
| --- | --- |
| リモート安全接続 | 固定グローバル IP やポート転送は不要。既定の Tailscale Funnel に加え、Tailscale Serve（Tailnet 内限定・インターネット非公開）と独自ドメインの Cloudflare 名前付きトンネルに対応し、用途に応じて安全に接続できます。 |
| マルチデバイス連携 | 複数台の Windows・Linux・macOS コンピューターを同時に接続。デバイスごとに独立した名前・コネクタ・専用トークンを持ち、Muse からデバイス名で正確に指定でき、名前変更の確認同期にも対応します。 |
| ファイルアクセス権限 | 指定したフォルダーとそのサブフォルダー、またはローカルの固定ドライブを許可範囲として選択できます。認証情報や重要なシステムパスは既定で保護されます。 |
| リモートファイルツール | 高速なファイル名検索、フォルダー一覧、ファイル読み取り、書き込み・フォルダー作成を Muse から利用でき、大容量ファイルのチャンク読み取りや `raw=1` 生バイナリ直接転送にも対応します。 |
| 制御されたコマンド実行 | 既定ではオフです。有効にすると、許可済みのプロジェクトサブフォルダー内で開発ツールや制御された PowerShell / cmd を、ワークスペース固有 SID の Windows 書き込み制限付きサンドボックスと 3 段階承認のもとで実行でき、クロスデバイス リモート承認や期限付き自動承認も選択できます。 |
| 専用トークン | 「接続」で複数の Muse ごとに独立した専用トークンを作成し（SHA-256 ハッシュのみ保存、平文は 1 回限り表示）、操作やフォルダー範囲を個別に絞り込み可能。個別の有効化・ローテーション・取り消し、Muse 名の自動同期、呼び出し元記録と自動伏せ字に対応します。 |
| デスクトップ管理 | アクセスログと実行ログを統合した既定の「すべての種別」タイムラインで、時間範囲・結果・種別（すべての種別／ファイル操作／コマンド実行／承認履歴／アクセスログ／実行ログ）・キーワードによる絞り込みや連続ヘルスチェックの既定折りたたみに対応。「設定 → データ」で使用量確認・ログ消去・エクスポート（`JSONL` / `CSV`）やローカルインデックスを管理できます。バックグラウンド自動アップデート確認、Windows / macOS / Linux ネイティブのデスクトップ新バージョン通知（設定で切替可）、トレイメニューからの更新ダイアログ直行、GitHub 同期の変更履歴／リリースノートダイアログ、サインイン時のサイレント自動起動、閉じるときにシステムトレイへ最小化、終了時の管理下子プロセス自動クリーンアップ、简体中文 / English / 日本語 / 한국어 の 4 言語 UI に対応しています。 |

## ダウンロードとインストール

[GitHub Releases](https://github.com/Aenvo/MuseLink/releases/latest) から Windows x64、Linux x64、または macOS Universal（Apple Silicon・Intel 両対応）ビルドを選択してください（Windows 版には WebView2 が必要です）。

| 配布形式 | ダウンロードと起動 |
| --- | --- |
| Windows ポータブル版 | `MuseLink-<version>-windows-x64-portable.zip` をダウンロードし、アーカイブ全体を展開して `muse-connector.exe` を起動します（新バージョン通知とダウンロードページへの直接リンクに対応）。 |
| Windows インストーラー版 | `MuseLink-<version>-windows-x64-setup.exe` をダウンロードしてインストールします（「アプリ情報 → 更新を確認」から Minisign 署名検証付きのアプリ内更新・自動再起動に対応）。 |
| Linux AppImage | `MuseLink-<version>-x86_64.AppImage` をダウンロードし、実行権限を付与してそのまま起動します（Minisign 署名検証付きのアプリ内更新・自動再起動に加え、AppImageUpdate 用の更新情報と `.zsync` にも対応）。 |
| Linux deb | `MuseLink-<version>-linux-x64.deb` をダウンロードし、パッケージマネージャーでインストールします（新バージョン通知・リリースノート表示・ダウンロードリンクに対応）。 |
| macOS インストーラー（Universal） | `MuseLink-<version>-macos-universal.dmg` を開き、`MuseLink.app` を `Applications` へドラッグしてインストールします（Apple Silicon・Intel 両対応、新バージョン通知とダウンロードリンクに対応）。 |
| macOS ポータブル版（Universal） | `MuseLink-<version>-macos-universal.app.zip` を展開してそのまま `MuseLink.app` を利用できます。 |

同じリリースに含まれる `SHA256SUMS.txt` でダウンロードしたファイルを検証できます。MuseLink の実行ファイルとインストーラーはコード署名されていないため、Windows で不明な発行元の警告が表示される場合があります。Windows リリース向けの無料コード署名について [SignPath Foundation](https://signpath.org) へ申請済みです。署名ポリシーは [CODE_SIGNING_POLICY.md](./CODE_SIGNING_POLICY.md) をご覧ください。

> **macOS 初回起動時の重要なご注意：** macOS ビルドは Apple Developer ID による署名・公証（Notarization）を行っていないため、ブラウザーからダウンロードした初回起動時に Gatekeeper にブロックされます。次の手順で許可してください：
> 1. 一度 `MuseLink.app` を開こうとした後、**システム設定 → プライバシーとセキュリティ** の「セキュリティ」欄を開き、**このまま開く** をクリックします。
> 2. macOS Sequoia（15 以降）で「壊れているため開けません」と表示される場合は、ターミナルで一度だけダウンロード隔離属性を解除してください：
>    ```bash
>    xattr -dr com.apple.quarantine /Applications/MuseLink.app
>    ```
> （ローカルで直接ビルドしたい場合は、下の [ソースからビルド → Linux](#linux) / [macOS](#macos) を参照してください。）

## クイックスタート

既定の接続方法を使うには、[Tailscale](https://tailscale.com/download) をインストールしてサインインしてください。

1. 「概要」または「接続」で「設定ガイドを開始」をクリックします。
2. 許可するフォルダーまたはドライブを選択します。ドライブモードでは利用可能なローカル固定ドライブが既定ですべて選択されます。メニューを開いて絞り込めます。
3. Muse 専用トークンを生成し、選択した接続方式を準備します（Funnel は公開アクセスを許可、Serve は Muse を実行するクラウド PC が同一 Tailnet に参加していることを確認、Cloudflare は「接続」でドメインと名前付きトンネルを設定）。その後、接続を開始してエンドポイントを検証します。
4. このコンピューターのデバイス名を保存し、接続手順を Muse に送ります。Muse がその名前でコネクタを作成または更新したことを確認したら、Muse から表示されるセキュリティカードに専用トークンを貼り付けます。
5. 許可範囲内の機密でないファイルを選び、Muse が返す内容を確認します。

複数台のコンピューターを接続する場合は、それぞれ別のデバイス名、個別のコネクタ、個別の専用トークンを使用します。Muse には「ノートパソコンで `hello.txt` を探して」のようにデバイス名を指定して依頼してください。接続済みデバイスの名前を変更したいときは、「接続」で新しい名前を保存してから更新手順をコピーして Muse に貼り付けます。Muse から確認が届くと更新待ち状態が自動で解除されます。Muse 側で新しい名前を確認した後に「接続」から手動で確認することもできます。

最初にファイル権限を保存すると、バックグラウンドでファイルインデックスが作成されます（Windows は同梱の Everything を優先し、macOS はシステム標準の Spotlight 検索を優先して未インデックス領域では内蔵ディレクトリインデックスへ自動フォールバックします）。個別の Muse トークンの作成・ローテーション・有効化／無効化・取り消し・権限絞り込みは「接続」で、ローカルデータ・インデックスの使用量確認／再作成・ログの消去／エクスポート・全トークンの一括取り消しは「設定 → データ」で管理できます。表示言語（初回起動時はシステム言語を自動検出し、中国語・日本語・韓国語以外は英語を既定表示）、サインイン時の自動起動、閉じるときにシステムトレイへ最小化する設定、および新バージョンのデスクトップ通知のオン／オフは「設定 → 一般」から変更できます。初期の File Bridge（`/api/*`）互換が必要な場合は、「設定 → 互換性」から旧 `/api` インターフェースの切り替えと旧トークンの管理を行えます（MuseLink v0.1.0 以降は不要）。

## 権限と接続の境界

- **ファイルと機密パスの保護**：Muse の操作は保存されたアクセス権限の範囲と現在の OS アカウントの権限に制限されます。フォルダー選択時はファイルシステム上の識別情報で重複判定するため、大文字小文字を区別するボリュームでは同名異ケースのフォルダーを個別に許可できます。認証情報フォルダー、トークンを含む設定ファイル、ブラウザーの認証情報ストア（`~/.muse-bridge`、`~/.ssh`、`~/.aws`、`~/.gnupg`、`~/.docker`、`~/.kube`、`~/.azure`、gcloud、`~/.npmrc`、`~/.pypirc`、macOS の `~/Library/Keychains`、Chrome / Edge / Firefox の認証情報コンテナーなど）は既定で除外され、システムフォルダー、スタートアップ／自動起動フォルダー、シェルプロファイル、`.gitconfig`、アプリ自身のディレクトリ（macOS の `.app` バンドルを含む）は既定で書き込み保護されます。読み取りとアトミック書き込みは、開いた OS ハンドル越しに実パスと属性を検証して実行されます。
- **ワークスペースごとの書き込み制限付きサンドボックス**：ローカルコマンド実行は Windows 専用かつ既定でオフになっており、「ファイル権限」から有効化して読み書き可能な範囲を少なくとも 1 つ許可した場合のみ Muse への接続手順に案内されます（有効化後は接続手順を送り直してください）。コマンドは Windows の書き込み制限付きサンドボックス（`CreateRestrictedToken(WRITE_RESTRICTED)` と `JobObject` によるメモリ・プロセス数のハード制限。実行タイムアウトは Job Object の時間制限ではなくランタイム側のポーリングで強制）内で実行され、ワークスペースの正規パスから SHA-256 で派生した固有 SID により、書き込み先を対象のプロジェクトサブフォルダーとジョブ専用の一時フォルダーに制限します（ドライブルート直下での実行は拒否され、兄弟・親フォルダー間でも互いに書き込めません）。ただし、制限付きトークンには `Everyone`（S-1-1-0）と `RESTRICTED`（S-1-5-12）の SID も含まれるため、これらの SID に書き込み権限が与えられている場所（Everyone に書き込みを許可した共有フォルダーやカスタム ACL のフォルダーなど）にも書き込めます。また、サンドボックスが制限するのは書き込みのみで、読み取りは隔離されず実行ユーザーの権限で行われます。内部環境変数や認証情報系の環境変数は除去され、サンドボックス初期化に失敗した場合は非サンドボックスへフォールバックせず失敗で停止します。
- **3 段階のリスク分類・クロスデバイス リモート承認・期限付き自動承認**：
  - **自動許可**：プロジェクト内の一般的な読み取り専用コマンドや標準ビルド／テストコマンド（`git status`/`diff`/`log`、`cargo test`/`check`、`pnpm build`、`pytest` など）は中断なく実行され、短時間で完了した場合は HTTP 200 を直接返します。読み取り専用の直接実行コマンドはワークスペースの書き込み ACL を変更しません。
  - **プロジェクト単位のセッション承認と読み取り専用診断**：プロジェクト内で初めて `powershell` / `cmd` を使う場合、読み取り専用の Windows 診断（`sc query`/`qc`・`reg query`・`wevtutil qe`/`gl`/`el`・`driverquery`・`systeminfo`）、依存関係の追加・変更、または `git push` を実行する場合は、ローカル承認ダイアログまたはペアリング済みリモート承認コンソールへ通知します（デスクトップ・Web 共通で 3 分 / 180 秒未応答時は自動拒否）。`GET /agent/v1/exec/<job_id>?wait_ms=20000` で結果を即座に受け取り、「今回のみ許可」または「このセッションでプロジェクトを許可」（4 時間有効・フォルダー単位で分離）を選択できます。
  - **常に単回承認**：機密パス、親ディレクトリ参照（`..`）、強制プッシュ、再帰／強制削除、システム変更ツール、難読化スクリプト、ダウンロード＆即時実行（download cradle）、または `unsandboxed` 指定のリクエストは、セッション許可を使えず常に 1 回ごとの承認が必要です。
  - **クロスデバイス リモート承認コンソールと帯域外ゼロトラスト分離（`/approval`・既定オフ）**：Windows の「ファイル権限」からオンにできます（オフ時は `/approval/*` すべて 404）。帯域外の資格情報分離と最小権限の原則で設計されています：
    - **双方向の資格情報分離**：`/approval/*` は `Authorization` ヘッダー付きリクエストを厳格に拒否するため、Muse の `mfa_` トークンでは**承認画面へのアクセス・自己承認・自動承認の有効化が一切できません**。逆に承認ブラウザー側は `HttpOnly; SameSite=Strict`（HTTPS 時は `Secure` 付与）の `mas_` セッション Cookie のみを使用し、`/agent/v1/*` のファイル／コマンド API は呼び出せません。
    - **総当たり・CSRF・XSS・クリックジャッキング対策**：3 分間 1 回限りの高エントロピー・メモリ限定ペアリングコード（使用後即破棄・試行制限付き）で登録し、全書き込み API で `X-MuseLink-CSRF` ＋ `Sec-Fetch-Site` / `Origin` を検証、厳格な CSP・`X-Frame-Options: DENY`・`X-Content-Type-Options: nosniff`・`Cache-Control: no-store` を付与します。ディスク上の `remote-approval.json` にはソルト付きハッシュと 10 万回反復の独立 PIN ハッシュのみを保存し、機密パス保護（AI から不可視）およびログ内の `mas_` 自動伏せ字の対象です。
    - **L1 縮小限定ポリシーと推奨構成**：**公式推奨構成は「Tailscale Serve（Tailnet 内のみ）＋独立高リスク確認 PIN」**です。公開トンネル（Funnel / Cloudflare）利用時は `/approval` ペアリング画面に外部から到達できるため、必ず独立 PIN を有効にしてください（未設定時は「接続」とリモート承認設定に警告バナーを表示します）。「リモート優先 / リモートのみ / 両方同時通知」ルーティング（リモート優先は最小化時にローカルのフォーカスを奪わず、オフライン時のみローカルへフォールバック。リモートのみはフォールバックせずタイムアウト失効）、高リスク確認 PIN（拒否・緊急停止は PIN 不要）、単一 Muse トークンの L1 緊急無効化に対応し、**対象 PC の `AccessPolicy` 許可フォルダー範囲をリモートから追加・拡大することは禁止されています**。
  - **段階別の期限付き自動承認（メモリ限定・永続化なし）**：有人監視下の短時間トラブルシューティングでの利用を推奨し、作業終了後は直ちに取り消してください。単一の Muse トークンに対し「レベル 2・サンドボックス内」または「レベル 3・高リスク完全自動」（15 / 30 / 60 分または最大 24 時間、レベル 3 の 4 時間超は時間数の再入力確認が必要）を一時付与でき、リスク・免責確認ダイアログ（レベル切替時にチェック自動リセット＋誤操作防止カウントダウン）、両端の常駐赤／アンバー警告バナー、ワンクリック「取り消して中断」を備えます。再起動・一時停止・コマンド実行オフ・トークン無効化で即座に消去され、すべての実行は監査ログに記録されます。
- **緊急停止・伏せ字・クリーン終了**：コマンド実行のオフや接続の一時停止を行うと、すべての実行中コマンドと承認待ちジョブを即座に中止して子プロセスツリーを終了します。個別の Muse 専用トークンを無効化・ローテーション・取り消した場合は、そのトークンのジョブとセッション許可のみ停止し、他の接続済み Muse には影響しません。ファイル権限を縮小して保存した際も、権限を失ったプロジェクトの実行中コマンド（子プロセスを含む）を停止し、関連する承認とセッションを取り消します（書き込み済みファイルは保持され、他プロジェクトは継続します）。監査ログ・実行時ログは `mfa_` 専用トークンを自動で伏せ、呼び出し元トークン名を記録し、「ログ」画面では既定の統合タイムラインで連続する正常ヘルスチェックを折りたたみつつ、「ファイル操作」「コマンド実行」「承認履歴」（承認失効記録を含む）、「アクセスログ」「実行ログ」で絞り込みおよび `JSONL` / `CSV` エクスポートができます。アプリ終了時には Windows の JobObject 経由で管理下の `Everything.exe`、`cloudflared`、コマンド子プロセスを自動で終了します。
- **権限変更と旧 `/api` の互換性**：最初にアクセス権限を保存すると、選択した範囲に対して検索・読み取り・書き込みが有効になります。指定フォルダーへ切り替えると元の許可範囲に含まれる操作だけが引き継がれ、フォルダーからドライブへ切り替える際は選択ドライブでの全操作有効化を確認します。初期の File Bridge 向け旧 `/api` インターフェースは既定でオフになっており（`/api/*` はすべて 404 を返し、旧トークンも自動生成せず、公開面は `/agent/v1` のみになります。旧 File Bridge のみを利用中の環境はアップグレード時に自動でオンを維持）、必要に応じて「設定 → 互換性」から切り替えられます。旧 API は指定フォルダーまたは既存の旧設定の範囲に限定され（現在の Muse のドライブ権限には影響しません）、旧 File Bridge の読み取り専用設定を維持し、旧 `/api/write` では文字列 `content` の明示指定を必須としています（空ファイルは `"content": ""`）。
- **複数 Muse トークン・接続診断とトンネル**：1 台のコンピューターで複数の Muse 向けに独立した専用トークンを作成できます（ディスクには SHA-256 ハッシュのみ保存し、平文は作成時・個別ローテーション時に 1 回限り表示してプライバシー保護クリップボードへコピー可能。従来の `agent-token` はアップグレード時に自動移行します）。トークンごとに操作権限とフォルダー範囲の絞り込み、個別の有効化・ローテーション・取り消し、および `POST /agent/v1/client/identity` による Muse 名の自動同期（AI が変更できないローカルメモと併用して承認ダイアログや監査ログに表示）に対応します。有効な認証済み Muse トークンは追加設定なしで隔離された診断ログ `GET /agent/v1/logs` も標準利用できます（`~/.muse-bridge` の生ログ保護は維持し、監査ログは呼び出し元 `token_id` のみに厳格隔離して `/approval/*`・他トークン・リモート端末 ID を除外、実行ログもホワイトリスト分類の伏せ字済みイベントのみ 30–50 件・32 KiB 以下で返却）。Linux と macOS では認証情報ディレクトリを `0700`、トークンファイルを `0600` の所有者限定権限で保護します。ローカルおよび接続先の認証確認には `GET /agent/v1/health` のみを許可する短命なメモリ限定プローブ資格情報を使用するため許可フォルダー数に影響されません。また認証済み Muse は読み取り専用の `GET /agent/v1/connection` から現在のトンネル方式・公開範囲（`tailnet` / `public`）・HTTPS ポート・`tailscale_cli_ready` / `cloudflare_configured` 準備フラグ・リモート承認／PIN の状態（ホスト名・トンネル ID・ローカルパスは非公開）を確認でき、`POST /agent/v1/connection/switch-request` でローカル確認付きのトンネル切替を要求できます（AI の無断切替は不可。常に `202 Accepted` で PC 側に専用確認ダイアログを表示し、確認後約 500ms で切替を実行。Cloudflare 未設定時は `409` で認証情報を AI 経由にせずローカル設定手順を案内し、Tailscale 切替時も設定済み Cloudflare 情報を保持）。一時的な障害では最長 2 分間隔のバックオフで自動復旧を継続します（ポートや転送設定の競合時は自動再試行を停止し、解消後に「今すぐ再試行」から復帰できます）。Cloudflare の名前付きトンネルはローカルの `/ready` でエッジ接続を確認し、「接続」画面にプロセス状態・エッジ接続・ローカル検証時刻・分類済みエラー診断（生ログは記録しません）を表示します。Muse クラウド PC が本機と同じ Tailscale ネットワークに参加しておりインターネットへ公開したくない場合は、「接続」で **Tailscale Serve（Tailnet 内のみ）** に切り替えられます。それ以外の場合は Tailscale Funnel または Cloudflare 名前付きトンネルをご利用ください。Tailscale Funnel はポート `443`（既定）・`8443`・`10000` に、Tailscale Serve は任意の HTTPS ポート（`1–65535`）に対応し、ポート `443` を使用する他のサービスと共存できます（選択したポートに同一ローカルポート向けの `tailscale serve` 設定がある場合、Funnel モードは自動で公開 Funnel へ昇格させず切り替えを案内し、Serve モードも公開中の Funnel を誤って引き継ぎません。既存の手動 Serve / Funnel 設定は借用扱いとなり、一時停止や終了時はローカル API のみ停止して手動設定や外部で変更された転送設定を保持します）。Cloudflare の名前付きトンネルにはアカウント内の利用可能なドメインが必要です。プロバイダーやポートの変更で接続 URL が変わった場合は Muse 側の URL も更新してください。
- **ファイルサイズ上限・大容量読み取り・条件付き書き込み**：`/agent/v1/read` の一括 JSON 読み取り上限は **10 MiB** で、読み取りおよび `/agent/v1/write` の応答に内容ハッシュ `edit_version` を返します。既存ファイルの更新時に `if_version` を渡すと同一 MuseLink インスタンス内の競合書き込みを HTTP 412 で検出し、再読込して統合できます（外部のローカルエディターはコミットロックを共有しません）。さらに `offset` / `limit` によるチャンク読み取り（総ファイルサイズに**固定上限なし**、JSON チャンクは既定 2 MiB・最大 4 MiB、`if_match` / `ETag` で途中変更を検出）と、`raw=1` による生バイナリ直接転送（Base64 膨張なし、1 リクエスト最大 32 MiB、4 MiB 超はトンネルの安定性のため 4 MiB チャンクを推奨）に対応しています。単一ファイルの書き込み上限は **10 MiB**、旧 `/api/read` は v0.3 互換のため **2 MiB** を維持しています。

## ソースからビルド

### Windows

Windows、WebView2、Node.js 22.12 以降、pnpm、Rust MSVC ツールチェーン、Visual Studio C++ Build Tools が必要です。リポジトリのルートから次を実行して開発環境を起動します。

```powershell
pnpm -C muse-connector install --frozen-lockfile
pnpm -C muse-connector tauri dev
```

開発モードでは本番とは分離されたローカル設定とシミュレーション接続を使用します。フロントエンドのビルド、テスト実行、NSIS インストーラー作成は次のとおりです。

```powershell
pnpm -C muse-connector build
cargo test --manifest-path muse-connector/src-tauri/Cargo.toml --locked
pnpm -C muse-connector tauri build --bundles nsis
```

インストーラーは `muse-connector/src-tauri/target/release/bundle/nsis/` に出力されます。`TAURI_SIGNING_PRIVATE_KEY` を設定せずに未署名のローカルインストーラーをビルドする場合は、`--config '{\"bundle\":{\"createUpdaterArtifacts\":false}}'` を付けて実行してください。バイナリのみ必要な場合は `pnpm -C muse-connector tauri build --no-bundle` を実行すると `muse-connector/src-tauri/target/release/muse-connector.exe` が生成されます。

### Linux

Rust ツールチェーン、Node.js 22.12 以降、pnpm、およびシステムパッケージ `build-essential`、`pkg-config`、`libwebkit2gtk-4.1-dev`、`libgtk-3-dev`、`libayatana-appindicator3-dev`、`librsvg2-dev`、`libsoup-3.0-dev`、`libxdo-dev`、`libssl-dev` が必要です。Debian / Ubuntu では次を実行します。

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev libxdo-dev libssl-dev
```

リポジトリのルートから実行します。

```bash
pnpm -C muse-connector install --frozen-lockfile
pnpm -C muse-connector build
cargo test --manifest-path muse-connector/src-tauri/Cargo.toml --locked
pnpm -C muse-connector tauri build --no-bundle
```

リリースバイナリは `muse-connector/src-tauri/target/release/muse-connector` に出力されます。ローカル UI 開発には同じく `pnpm -C muse-connector tauri dev` を使用できます（Windows と同じ分離構成）。

**設定：** Linux 版 Tailscale をインストールした後、一度 `sudo tailscale set --operator=$USER` を実行してください。実行しないとアプリから Funnel を構成できません（serve 設定が拒否されます）。

**制限：** サンドボックス付きコマンド実行（`exec`）は現在 Windows 専用です。Linux では無効のままフェイルクローズで動作します。

### macOS

Rust ツールチェーン、Node.js 22.12 以降、pnpm、および Xcode Command Line Tools（`xcode-select --install`）が必要です。リポジトリのルートから実行します。

```bash
pnpm -C muse-connector install --frozen-lockfile
pnpm -C muse-connector build
cargo test --manifest-path muse-connector/src-tauri/Cargo.toml --locked
pnpm -C muse-connector tauri build --bundles app --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

アプリバンドルは `muse-connector/src-tauri/target/release/bundle/macos/` に出力されます。バイナリのみ必要な場合は `pnpm -C muse-connector tauri build --no-bundle` を実行すると `muse-connector/src-tauri/target/release/muse-connector` が生成されます。ローカル UI 開発には同じく `pnpm -C muse-connector tauri dev` を使用できます。

**設定：** 公式サイトまたは Mac App Store から Tailscale アプリをインストールしてサインインしてください。アプリバンドル内の CLI（`/Applications/Tailscale.app/Contents/MacOS/Tailscale`）と Homebrew でインストールした `tailscale` / `cloudflared`（`/opt/homebrew/bin`）を自動検出します。「ローカルドライブを管理（選択した範囲で全操作を許可）」でデスクトップ・書類・ダウンロードなどの保護フォルダーへアクセスする際は、システム確認ダイアログで許可するか、「システム設定 → プライバシーとセキュリティ」で `MuseLink` に該当権限または「フルディスクアクセス」を付与してください。

**制限：** サンドボックス付きコマンド実行（`exec`）は現在 Windows 専用です。macOS では無効のままフェイルクローズで動作します。また、配布済みの macOS ビルドは現在アドホック署名かつ未公証のため、ブラウザーからダウンロードした初回起動時に Gatekeeper にブロックされます（上の「ダウンロードとインストール」の手順で許可するか、このセクションの手順でローカルビルドをご利用ください）。

## Server 版（コンテナゲートウェイ）

デスクトップアプリに加えて、画面を持たない `muselink-server` を提供します。社内ネットワークでコンテナを 1 つゲートウェイとして動かし、SSH 経由で複数の Linux サーバーを管理します。ホスト、トークン、承認、ログはすべてブラウザで操作します。

```bash
docker compose up -d --build
docker compose logs muselink   # 初回起動時に一度だけ使える初期化コードが表示されます
```

`http://127.0.0.1:18790/admin/` を開き、初期化コードで管理者パスワードを設定してから、次の手順で進めます。

1. 「ホスト」タブでゲートウェイの公開鍵をコピーし、各サーバーの専用アカウントの `~/.ssh/authorized_keys` に追加します。
2. 「ホスト」でアドレスとアカウントを入力し、ホストのフィンガープリントを取得して確認してから保存し、アクセスを許可するディレクトリを指定します。
3. 「トークン」で Muse ごとに専用トークンを作成します。利用できるホストと権限を絞れます。接続先 `<ゲートウェイのアドレス>/agent/v1` とトークンを Muse に渡します。
4. Muse から届いたコマンドは「承認」に表示されます。読み取り専用のコマンドは自動で実行され、それ以外は承認が必要で、高リスクのコマンドは毎回個別に確認します。

**設定：** `MUSELINK_LISTEN`（既定 `0.0.0.0:18790`）、`MUSELINK_DATA_DIR`（既定 `/data`）、`MUSELINK_WEB_DIR`、`MUSELINK_COOKIE_SECURE`（HTTPS 経由で使う場合は `1`）、`MUSELINK_ADMIN_PASSWORD`（任意。初回起動時にパスワードを設定します）、`MUSELINK_TAILSCALE_HOSTNAME`（内蔵 Tailscale ノードの名前。既定 `muselink`）、`MUSELINK_ENTRY_PORT`（外部アクセスの転送先ループバックポート。既定 `18791`）。データボリュームにはホスト一覧、トークンのハッシュ、パスワードのハッシュ、ゲートウェイの鍵、外部アクセスのサインイン状態とトンネルトークン、ログが保存されます。

**境界：**

- イメージには Tailscale と cloudflared が同梱されており、コンテナの外にリバースプロキシを用意する必要はありません。管理コンソールの「設定 → 外部アクセス」で Tailscale Funnel（インターネット公開）、Tailscale Serve（Tailscale ネットワーク内のみ）、Cloudflare 名前付きトンネル（インターネット公開）のいずれか 1 つを選んで有効にします。Tailscale はリンクまたは使い捨ての認証キーでサインインします。Cloudflare はトンネルトークンと公開ホスト名を入力し、Cloudflare 側でそのホスト名のサービスを `http://127.0.0.1:18791` に設定します。
- 外部アクセスが転送するのは `/agent/v1` だけで、管理コンソールは公開されません。サンプルでは管理コンソールのポートを `127.0.0.1` のみにバインドします。非 root・追加権限なしで動作し、`NET_ADMIN` も `/dev/net/tun` も不要です。
- コマンドは対象ホスト上でその SSH アカウントの権限で実行され、サンドボックスはありません。許可ディレクトリが制限するのはファイル用エンドポイントだけで、コマンドは制限しません。root ではなく、MuseLink 専用の制限付きアカウントを用意してください。
- ホストの公開鍵は登録時に固定され、一致しない場合は接続を拒否します。ファイルは SFTP 経由で読み書きし、解決後のパスが許可ディレクトリ内にあることを確認し、書き込みは一時ファイルに保存してからリネームします。
- 対象ホストは現在 Linux / POSIX シェルです。

**Docker を使わずにビルド：**

```bash
pnpm -C muse-connector install --frozen-lockfile
pnpm -C muse-connector build:admin
cargo build --manifest-path muse-connector/src-tauri/Cargo.toml --release --locked --no-default-features --features server --bin muselink-server
MUSELINK_DATA_DIR=./data MUSELINK_WEB_DIR=muse-connector/dist-admin muse-connector/src-tauri/target/release/muselink-server
```

## コミュニティ

本プロジェクトは [LINUX DO](https://linux.do/) コミュニティと連携・紹介されています。公開可能な不具合報告、互換性フィードバック、機能提案は GitHub Issues から歓迎しています。

## ライセンスと謝辞

本プロジェクトは [MIT License](./LICENSE) のもとでオープンソース公開されています。旧ファイル API は [muse-file-bridge](https://github.com/TTNAN/muse-file-bridge) v0.3 プロトコルに基づいています。サードパーティ製コンポーネントとライセンス表示については [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md) をご覧ください。
