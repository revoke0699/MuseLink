# 変更履歴

[简体中文](CHANGELOG.md) · [English](CHANGELOG.en.md) · [日本語](CHANGELOG.ja.md) · [한국어](CHANGELOG.ko.md) · [README に戻る](README.ja.md)

このファイルは MuseLink の機能追加、セキュリティ強化、不具合修正を記録し、リポジトリのプッシュおよびリリースと同期して更新されます。

## [Unreleased]

### 新機能
- **Server 版（コンテナゲートウェイ）を追加**：社内ネットワークで `muselink-server` コンテナを 1 つ動かすだけで、SSH 経由で複数の Linux サーバーを管理できます。ホスト、トークン、承認、ログはブラウザの管理コンソールで操作します。
  - イメージに Tailscale と cloudflared を同梱しました。管理コンソールの「設定 → 外部アクセス」で Tailscale Funnel、Tailscale Serve、Cloudflare 名前付きトンネルを有効にでき、コンテナの外にリバースプロキシは不要です。転送されるのは `/agent/v1` だけで管理コンソールは公開されず、トンネルトークンはデータボリュームにのみ保存され、再表示されません。
  - Tauri に依存しない `muselink-server` バイナリ（Cargo フィーチャー `server`。デスクトップ版は既定の `desktop`）、`Dockerfile`、`docker-compose.yml` を追加しました。コンテナは非 root ユーザーで動作し、`MUSELINK_*` 環境変数で設定します。
  - `/agent/v1` に `GET /hosts` を追加し、ファイルとコマンドのエンドポイントは `host` で対象を指定します。ファイルは SFTP 経由で読み書きし、解決後のパスが許可ディレクトリ内にあることを確認し、書き込みは一時ファイルに保存してからリネームします。ホストの公開鍵は登録時に固定します。
  - コマンドは Linux シェルのルールで分類します。読み取り専用は自動実行、それ以外は管理コンソールでの承認が必要（時間限定の承認省略も可能）、高リスクは毎回個別に確認します。タイムアウトまたはキャンセル時にはリモートのプロセスグループを終了します。
  - 管理コンソール `/admin/` はパスワードログイン（PBKDF2-HMAC-SHA256）、HttpOnly セッション Cookie、CSRF 検証を使用します。初回起動時はコンテナログに表示される一度限りの初期化コードでパスワードを設定します。

## [v0.5.6] - 2026-12-07

### 不具合修正・改善
- **Windows のコマンド実行で PyTorch / CUDA / 大規模ビルド等がメモリ上限によりクラッシュする問題とクラッシュダイアログによるハングを修正**（[#42](https://github.com/Aenvo/MuseLink/issues/42) · [@teddyztd](https://github.com/teddyztd) 報告）：Windows サンドボックスの JobObject メモリ・プロセス数上限を物理メモリ連動へ引き上げ、明示承認された `unsandboxed` コマンドでは人為的な上限を撤廃し、`SEM_NOGPFAULTERRORBOX` 継承によりクラッシュ時のモーダルダイアログ待機を防止しました。
  - ハードコードされていた `2 GiB` の `JOB_OBJECT_LIMIT_JOB_MEMORY` をホスト物理メモリの 50%（`4–16 GiB` にクランプ）へ変更し、既定のプロセス上限を `64` から `256` へ拡大。ローカル `config.json` にローカル専用の `exec_memory_limit_mb` を追加しました（`0` でコミット上限無効、正値は `512 MiB–256 GiB` にクランプ）。
  - 明示承認された `unsandboxed` ジョブは `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` のみ付与して子プロセスツリー回収を維持しつつメモリ／プロセス数上限を外し、`core/sandbox.rs` で子プロセス起動前に `SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX` を有効化しました。

## [v0.5.5] - 2026-12-07

### 新機能
- **Rust バックエンド全体の 4 言語ローカライズと回帰防止ガードを導入**（[#35](https://github.com/Aenvo/MuseLink/pull/35)・[#36](https://github.com/Aenvo/MuseLink/pull/36)・[#37](https://github.com/Aenvo/MuseLink/pull/37)・[#38](https://github.com/Aenvo/MuseLink/pull/38) · [@andyvandaric](https://github.com/andyvandaric)）：バックエンドのすべてのエラー文言・状態メモ・実行ログがアプリの言語設定（簡体字中国語・英語・日本語・韓国語）に完全追従するようになり、非中国語環境でのハードコードされた中国語出力を解消しました。
  - `profile.rs` に `CURRENT_LANGUAGE`・`msg`/`msgf`/`msg_for`/`msgf_for` および 2 つの静的ガードテスト（除外リスト空の `no_hardcoded_cjk_outside_localization_calls` と、日韓スロットへの英語プレースホルダー混入を防ぐ `no_english_placeholders_in_ja_ko_slots`）を追加し、テストビルドでは `#[cfg(test)] thread_local!` によるスレッド分離で並列テスト間の競合を解消しました。
  - 全 24 個の本番バックエンドソースファイル（`v0.5.4` で追加された `core/everything.rs` の縮退ログおよび `tunnel.rs` のポート自動リロケーションエラーを含む）の日本語・韓国語訳を漏れなく補完しました。

### 不具合修正・改善
- **全言語で製品名を MuseLink に統一**：簡体字中国語 UI の見出し・ウィンドウタイトル・システムトレイ・設定／情報画面・更新通知・リモート承認コンソールを含め、製品名を `MuseLink` に統一しました。
- **コピーボタンのフィードバック動作を統一**：「安全にトークンをコピー」「トークンをコピー」「専用トークンをコピー」「接続手順をコピー」「名前変更手順をコピー」および URL コピーボタンすべてで、クリック後にアイコンをチェックマークへ切り替え、2 秒間「トークンをコピーしました／手順をコピーしました／コピーしました」とトースト通知を表示するように統一しました。
- **Muse セキュリティカード登録時にルート `GET /` が 404 を返して接続に失敗する不具合を修正**（[#41](https://github.com/Aenvo/MuseLink/issues/41) · [@KenNakanaka](https://github.com/KenNakanaka) 報告）：公開 URL のルートパス `/` に機密情報を含まない最小限の稼働応答を追加し、セキュリティカードの疎通確認を通過して `/agent/v1` のトークン検証へ進めるようにしました。
  - `core/api.rs` のルートルーターへ `GET /`（Axum により `HEAD /` も自動対応）を追加し、旧 `/api/*` の有効・無効にかかわらず `Cache-Control: no-store` 付きで `200 {"ok":true}` を返却します。バージョン・パス・トークン状態は一切露出せず、`allow_unauth` のレート制限（超過時 `429`）を維持し、`POST /` や未定義パスは引き続き `404` とします。
  - 公開疎通チェックは `Stats::hit_public` で計測して認証失敗数やファイル活動統計を汚染しないようにし、`health_probe_audit_states` で初回の `200` を記録しつつ連続する `200` の重複記録を抑制（エラーや再接続時にリセット）。単体テストと実 TCP ループバック契約テスト（`tests/tcp_contract.rs`）も追加しました。
  - `lib.rs` と `service.rs` で起動時の言語初期化を前倒し（OS 言語で仮設定し、`AccessRuntime::open` より前に `desktop-state.json` の保存言語を反映）し、起動直後の構成エラーもユーザー言語で表示されるようにしました。

## [v0.5.4] - 2026-12-06

### 新機能
- **Tailscale HTTPS ポート競合時の自動リロケーションに対応**（[#34](https://github.com/Aenvo/MuseLink/pull/34) · [@andyvandaric](https://github.com/andyvandaric)）：Tailscale Funnel / Serve 起動時に設定済み HTTPS ポートが他サービスで使用中の場合、空き候補ポートへ自動切替して継続稼働し、接続画面・初回ガイド・`/agent/v1/connection` で実稼働ポートと切替元ポートを表示します（保存済みポート設定は上書きしません）。
  - Funnel は設定ポート優先後に `8443` / `443` / `10000` の順で探索し、Serve は設定ポートから最大 10 候補を昇順探索します（空き状態の明示的 `443` は維持し、フォールバック時は `443` を回避）。`POST /agent/v1/connection/switch-request` による本機確認済み切替では確認ポートを固定し、競合時は無断変更せずエラーを返します。
  - `TunnelStatus` / `TunnelObservation` に実行時専用の `effective_https_port` と `relocated_from` を保持し（`desktop-state.json` は未変更）、`reconcile_tunnel` による定期監視でも維持したうえで UI から 4 言語バナーを 1 回だけ表示します。
- **ローカル設定による `exec` 同時実行上限の調整に対応**（[#30](https://github.com/Aenvo/MuseLink/pull/30) · 関連 [#28](https://github.com/Aenvo/MuseLink/issues/28) · [@andyvandaric](https://github.com/andyvandaric)）：ハードコードされていた同時実行上限 4 をローカル `config.json` で設定可能な有界値（既定 8・範囲 1–32）へ変更し、短時間待機をファイル操作スロット外へ移すことで複数エージェント利用時の詰まりを解消しました。
  - `core/config.rs` の `BridgeConfig` に `exec_concurrency_limit` を追加（ローカル設定専用で `/agent/v1/*` やリモート承認からは変更不可、`1..=32` にクランプし無制限モードなし）。`core/exec_runtime.rs` は全トークン共通の上限管理と HTTP `429` 応答を維持します。
  - `agent_exec_submit` の `wait_ms` 待機を `file_jobs` 許可の外側へ移し、`ExecJobStatus::Running && wait_ms != Some(0)` の場合のみ実行するよう限定したため、`AwaitingApproval` は即座に `202` を返し `/read`・`/write`・`/list` を遅延させません。

### 不具合修正・改善
- **Tailscale 初回接続ガイド・事前チェック・ステータス分類の改善**：`HTTPS Certificates` 無効時や Tailscale 未サインイン時に「ポートの競合 / ローカルポート競合」と誤表示される不具合を修正し、接続画面と初回ガイドで Tailscale のサインイン状態および `HTTPS Certificates` を事前に非同期検知して DNS 設定画面への直行ボタンと再検出を提供しました。また未検出ツール名（Tailscale / cloudflared）を明示し、ウィンドウ復帰時に依存関係を自動再検出するようにしました。
  - `src/lib/connection-presentation.ts` と `src/App.tsx` で `!api_up && health === "Conflict"` の場合のみローカルポート競合とし、トンネル設定や前提不足は「接続の確認が必要」として `HTTPS Certificates` 関連エラーに `open_tool_setup("tailscale_dns")` ボタンを付与しました。
  - `src-tauri/src/tunnel.rs`・`service.rs`・`lib.rs` にキャッシュ付き非同期コマンド `check_tailscale_preflight`（`tailscale status --json` の `BackendState` / `CertDomains` を解析）を追加し、Windows の `%ProgramFiles%\Tailscale\tailscale.exe` と `%ProgramFiles(x86)%` 探索を補完。`src/lib/use-bridge.ts` はツール未検出または事前チェック未完了時のウィンドウ復帰で自動再検出します。
  - `src/pages/connection.tsx`・`src/components/setup-guide.tsx`・`src/components/connection-switch-dialog.tsx` および 4 言語 `README*.md` で `MagicDNS` / `HTTPS Certificates` ガイドと DNS 直行リンクを既定の Tailscale Funnel と初回ガイド手順 2 にも展開し、Muse クラウド PC を基準に Tailscale Serve と Funnel の使い分けを明確化しました。
- **ログ・診断機能の P2 強化（監査エラー理由・赤黄リスク階層バッジ・環境スナップショット付きエクスポート・Everything 縮退診断ログ）**：失敗した監査ログと `GET /agent/v1/logs` に伏せ字済みのエラー要因を付与し、ログ画面で赤／黄バッジと実行ログ分類タグを表示、エクスポート出力には環境スナップショットと既定オンのローカルパス／ドメイン伏せ字スイッチを追加、さらに Windows Everything の起動・NTFS 失敗を静かに握りつぶさず記録するようにしました。
  - `core/audit.rs` と `core/api.rs` で `AuditEntry` に任意の `error` フィールドを追加（`code >= 400` 時に伏せ字化・160 文字以内で記録し、`GET /agent/v1/logs`・一覧要約・詳細モーダルへ露出）。
  - `src/pages/logs.tsx` で `Badge` の `danger`（`error` / `5xx` / `401` / `403`）・`warning`（`warning` / その他 `4xx`）を適用し、`info` と HTTP `2xx` を落ち着いた「正常」表示に統一、単一の分類タグと独立した「操作 → 詳細」列および詳細モーダル上部の構造化サマリー（種別・結果・発信元・エンドポイント・パス・サイズ・失敗理由）＋展開済み JSON 表示へ刷新。`src/components/log-export-dialog.tsx` と `src-tauri/src/lib.rs` で JSONL/CSV 先頭に環境スナップショット（バージョン・OS・アーキテクチャ・導入形態・トンネル・ポート・依存・インデックス状態）を付与し、ローカルパス・URL・`*.ts.net`・独自ドメイン・トンネル ID の伏せ字化切替に対応しました。
  - `core/everything.rs` を `RuntimeLogCategory::Index`（60 秒重複抑制）へ接続し、作業ディレクトリ作成失敗・管理／NTFS インスタンスの起動失敗や異常終了・ボリューム検証未完了時に伏せ字済み OS エラーを記録します。
- **ユーザーホームが Junction／シンボリックリンク環境で Agent トークンを保存できない不具合と初回起動時のログ書き込み失敗を修正**（[#40](https://github.com/Aenvo/MuseLink/issues/40) · [@applemoremore](https://github.com/applemoremore) 報告）：Windows の Directory Junction 移行済みプロファイルや Unix のシンボリックリンク配下でも Agent トークン保存・リモート承認設定・インデックスキャッシュ削除・ホーム配下の通常フォルダ許可およびデスクトップ検出が誤ブロックされないようにし、初回起動時にデータフォルダ未作成で `entity not found` になる不具合も解消しました。
  - `core/config.rs`・`profile.rs`・`service.rs`・`core/access_runtime.rs` で OS が返す基準ディレクトリ（`dirs::home_dir()`・`dirs::data_local_dir()`）のみを正規化（通常の Windows ドライブでは `\\?\` 接頭辞を除去）し、許可フォルダやデスクトップ検出でも先頭のホーム接頭辞のみを実パスへ置換します。`.muse-bridge` 自体・認証ファイル・ホーム配下のサブフォルダに置かれた Junction／シンボリックリンクは従来通り `reject_reparse_ancestors` とハンドル検証で厳格に拒否します。
  - `core/audit.rs` の `Audit::append` でファイルを開く前に親ディレクトリを作成（`storage::atomic_write` と同等）して Windows 初回起動時の `server.log` `entity not found` を解消し、Junction／シンボリックリンクおよび親ディレクトリ自動作成の単体テストを追加しました。

## [v0.5.3] - 2026-12-06

### 新機能
- **隔離された Muse 向け診断ログ API（`GET /agent/v1/logs`）**：`~/.muse-bridge` 配下の生ログファイル保護を維持したまま、有効な認証済み Muse は追加設定なしで自身の伏せ字済み監査ログとトンネル／インデックス／状態イベントだけを安全に参照でき、リモート診断を迅速化します。
  - `GET /agent/v1/logs` は有効な認証済み Agent トークンのみ許可（未認証・旧トークン・ヘルスプローブ資格情報は拒否）。監査ログは呼び出し元 `token_id` に厳格限定し、他トークン・`/approval/*`・旧 `/api/*`・`/internal/timed-grant` を除外し、`actor` 内のリモート承認端末 ID・名称も除去します。
  - `Audit` にホワイトリスト制の `RuntimeLogCategory`（`tunnel` / `index` / `health` / `service`）を導入して未分類や内部管理ログを不可視化。URL・ローカルポート・ホスト絶対パス・トークンを伏せ字化し、既定 30 件（最大 50 件）・32 KiB 以下のハード上限（`truncated` 付き）で返却します。
- **Muse 起点・本機確認型のトンネル切替と Cloudflare 手順案内**：認証済み Muse は `GET /agent/v1/connection` で `tailscale_cli_ready` / `cloudflare_configured` 準備フラグ（ドメインや認証情報は非公開）を確認し、`POST /agent/v1/connection/switch-request` で Serve / Funnel / Cloudflare 切替を要求できます。AI による無断切替は不可で、全方向（Funnel → Serve を含む）が PC 側の専用確認ダイアログを経て、確認後約 500ms 遅延で切替を実行します。
  - 有効な `POST /agent/v1/connection/switch-request` は現在のトンネルを切らずに `202 Accepted` を返し、同一トークンから `GET /agent/v1/connection/switch-request/{id}` で結果照会が可能。確認ダイアログには発信元 Muse（旧名・メモ含む）・切替前後方式・公開範囲変化・旧 URL 無効化警告を表示し、リモート `/approval` からの代理承認は禁止しています。
  - Cloudflare 未設定時は直ちに `409 cloudflare_not_configured` と段階的なローカル設定案内を返し（AI 経由で認証情報を渡さない）、`DesktopState` に `saved_cloudflare` を保持して Tailscale へ戻した後も再切替できるようにしました。

### 不具合修正・改善
- **内蔵 API 起動ヘルスプローブの堅牢化と詳細な失敗診断ログ出力**（[#39](https://github.com/Aenvo/MuseLink/issues/39) · [@zzahng87-cell](https://github.com/zzahng87-cell) 報告）：起動時および定期監視のローカルヘルスチェックで TCP FIN を待たず `Content-Length` / `chunked` 受信完了時点で即座に判定するよう改善（`HTTP/1.0` および透過ループバックプロキシ対応）し、失敗時の正確な段階・OS エラーコード・伏せ字済みステータス行を `server.log` に記録するようにしました。
  - `service.rs` の `probe_owned_api` / `probe_owned_agent_api` を `probe_local_http_health` へ統合し、`Host: 127.0.0.1:<port>` と 5 秒タイムアウトを採用。失敗時は `RuntimeLogCategory::Health` で `stage`（`connect` / `write` / `read` / `status` / `body`）・`ErrorKind`・OS エラー番号・受信バイト数・短縮ステータス行のみを記録（トークンや外部本文は非記録）し、6 シナリオのクロスプラットフォーム単体テストを追加しました。
- **接続テスト・Cloudflare トンネル終了・起動エラーの失敗診断ログを拡充し、更新警告フィルタ漏れを修正**：接続テスト失敗、`cloudflared` 異常終了、内蔵 API タスク中断、ポートバインド／起動設定エラー時の伏せ字済み診断詳細を `server.log` へ記録するようにし、更新チェック警告が「エラーと警告」フィルタから漏れる不具合を修正しました。
  - `lib.rs` / `service.rs` で `test_public_connection` 失敗時の段階・HTTP ステータス・下位 IO エラー番号を `RuntimeLogCategory::Health` へ記録（URL や応答本文は非記録）。さらに `service.rs` で `api_task` 終了理由・`TcpListener::bind` の OS エラー番号・起動設定エラーを記録し、`publish()` のログレベルを `Health` 状態に応じて分類（`Down`/`Conflict` は `error`、`Degraded` は `warning`）しました。
  - `tunnel.rs` で `cloudflared` の終了コードと伏せ字済みエラー末尾行（URL・ホストパス・トークンをマスク）を収集し、`edge_ready` も `Host: 127.0.0.1:<port>` と HTTP 応答境界読み取りへ堅牢化。`updater.rs` の 9 箇所の `"warn"` を `"warning"` に統一し、`audit.rs` のロック `.unwrap()` を解消しつつ過去ログの `"warn"` 互換を維持しました。

### エンジニアリング・テスト改善
- **コマンド承認待ちキューのフラッド防止上限を追加**：`POST /agent/v1/exec` の承認待ちキューにトークン別・全体ハード上限を設け、暴走や再試行ループによるデスクトップ承認ダイアログの溢れや他トークンの枯渇を防止しました。
  - `core/exec_runtime.rs` にトークン別最大 8 件（`MAX_PENDING_APPROVALS_PER_TOKEN`）・全体最大 24 件（`MAX_PENDING_APPROVALS`）の上限を実装し、超過時は HTTP `429`（`too many pending approvals; wait for approval or expiry`）を返す単体テストを追加しました。
- **Agent トークンストアの直接単体テストを追加**（[#31](https://github.com/Aenvo/MuseLink/pull/31) · [@andyvandaric](https://github.com/andyvandaric)）：`core/agent_tokens.rs` にハッシュ保存・認証照合・旧トークン移行の冪等性・ストア読込ガード（バージョン・32 件上限・ID 重複・サイズ上限）の単体テストを追加しました。
- **フロントエンド多言語テーブル純度チェックの追加**（[#27](https://github.com/Aenvo/MuseLink/pull/27) · [@andyvandaric](https://github.com/andyvandaric)）：`pnpm build` 実行前に `messages.ts` の英語・日本語・韓国語テーブルへの他言語文字混入を自動検出し、CI 単体テストへ組み込みました。
  - `muse-connector/scripts/check-en-purity.mjs` と `check-en-purity.test.mjs` をマージし、`japanese` のハングル混入・`korean` の仮名混入・0 件パース防止へ拡張のうえ `.github/workflows/windows.yml` で `node --test` を実行します。
- **Tailscale Serve/Funnel タイムアウト・借用マッピング回帰テストを拡充**（[#25](https://github.com/Aenvo/MuseLink/pull/25) · 関連 [#24](https://github.com/Aenvo/MuseLink/issues/24) · [@KammyAugust11](https://github.com/KammyAugust11)）：借用マッピング時の HTTPS 事前確認スキップ、空の `CertDomains`、残りのタイムアウト文言の回帰テストを固定しました。
- **GitHub Actions の Node.js 20 非推奨警告を解消**：非推奨の Node.js 20 向けアクションをネイティブ Node.js 24 対応メジャー版へ更新しました。
  - `.github/workflows/windows.yml`、`release.yml`、`signpath-test.yml` を `actions/checkout@v6`・`actions/setup-node@v6`・`pnpm/action-setup@v6`・`actions/upload-artifact@v7`・`actions/download-artifact@v8` へ更新しました。

## [v0.5.2] - 2026-12-05

### 新機能
- **バックグラウンド自動アップデート確認・3 OS ネイティブデスクトップ通知・トレイからの新バージョン直行**：メインウィンドウをシステムトレイに隠している間もバックグラウンドで更新を確認し、新バージョン検出時に Windows / macOS / Linux のネイティブ通知でお知らせします（同一起動セッション内の重複通知を抑えつつ、アプリ終了・再起動後の次回起動時には再度通知。「設定 → 一般」でオン／オフ可能）。トレイメニューの「新バージョン vX.Y.Z が利用可能」から更新詳細ダイアログを直接開けます。
  - Rust 側の `updater.rs` にバックグラウンドチェッカー（起動 15 秒後に初回確認、成功後は 8 時間間隔、失敗時は 30 分後に再試行）を追加し、`tauri-plugin-notification` と `tray.rs` の動的トレイ項目（Linux AppIndicator のスレッド安全性のため表示切替時のみメインスレッドでメニュー再構築）を連携しました。
  - `DesktopState` に `update_notifications_enabled`（既定オン）を追加して設定画面および 4 言語 UI へ反映し、`use-updater.ts` をバックエンドイベント購読へ移行して、通知やトレイクリック時にウィンドウを前面表示して「アプリ情報 → 更新詳細」へ直行するようにしました。
- **読み取り専用接続姿勢エンドポイント `/agent/v1/connection`**：認証済みの Muse が現在のトンネル方式・公開範囲（`tailnet` / `public`）・HTTPS ポート・リモート承認／PIN 設定状況を読み取り専用で確認でき、セキュリティ設定の点検案内に活用できます。
  - `core/api.rs` と `service.rs` に `GET /agent/v1/connection` を追加（Agent トークン認証のみ許可し、未認証・旧トークン・ヘルスプローブ資格情報は拒否）。`version`・`provider`・`exposure`・`tailnet_only`・`https_port`・`tunnel_enabled`・`desired_enabled`・`remote_approval`（`enabled` / `mode` / `pin_configured`）を返し、ホスト名・トンネル ID・ローカルパスは一切露出しません。4 言語の接続手順（`agent-setup.ts`）にも記載しました。

### 不具合修正・改善
- **Tailscale 1.106.4 以降で「Tailscale 設定構造が不明なため転送を変更しませんでした」と誤判定される不具合を修正**（[#23](https://github.com/Aenvo/MuseLink/issues/23) · [@pansy023](https://github.com/pansy023) 報告）：最新 Tailscale の `ServeConfig` トップレベルキーに対応して接続開始・切替時の誤ブロックを解消し、将来未知キーが現れた場合もトップレベルキー名のみを伏せ字安全に表示します。
  - `tunnel.rs` で公式 `ServeConfig` の全 6 キー（`Web`・`TCP`・`AllowFunnel`・`Services`・`Foreground`・`ETag`）を認識し、`ETag` と `Services` を安全に許容するとともに `Foreground` 内のネスト設定を再帰的に検査して `https_port` 競合を検出します。未知キー検出時はドメインやパスを露出せずソート済みキー名のみ表示し、`i18n.tsx` / `messages.ts` の 4 言語診断と単体テストを追加しました。
- **Tailscale Serve/Funnel 初回有効化時のタイムアウトを修正し HTTPS Certificates 事前確認を追加**（[#24](https://github.com/Aenvo/MuseLink/issues/24) · [@duyulo](https://github.com/duyulo) 報告）：新規 Serve/Funnel マッピング作成前に Tailnet の HTTPS Certificates 有効化状態を事前確認して分かりやすい対処手順を案内するとともに、初回証明書発行に備えて書き込み操作のタイムアウトを 90 秒へ延長し、タイムアウト時に該当サブコマンドを表示します。
  - `tunnel.rs` で新規作成前に `tailscale status --json` の `BackendState == "Running"` および空でない `CertDomains` を検証（未設定時は `configuration_conflict` として無駄な再試行を停止）。`run_cli` を読み取り 15 秒・Cloudflare 書き込み 30 秒・Tailscale `serve`/`funnel` 書き込み 90 秒に分離し、トンネル ID・ホスト名・ローカルポートを露出しないサブコマンド名付きエラーと 4 言語診断・単体テストを追加しました。
- **ログ画面の刷新・全画面コピー通知の統一・概要ページの冗長カード整理**：ログ画面の既定を「すべての種別」統合タイムラインとし、検索欄右側のツールチップ付きヘルスチェック折りたたみアイコン、トラブルシューティング向けの時間プリセット（全期間／5 分／15 分／1 時間／6 時間／今日／24 時間／7 日間）と日付またぎ時の月日表示、20／50／100 件ページネーション、「コマンド実行」「承認履歴」での承認・失効イベント一元表示、詳細ダイアログの右上コピーアイコンとアプリ全体のコピー完了トースト統一、さらにトークン作成・接続済み後の概要ページに残っていた冗長な案内カードの非表示化を行いました。
  - バックエンド `core/api.rs` で `/agent/v1/health` と `/api/health?compact=1` の定常連続 200 の重複ディスク記録を抑制（状態変化・失敗・回復は必ず記録）し、フロントエンド `logs.tsx` / `log-export-dialog.tsx` に `all` / `approvals` 範囲、`アクセス` / `実行` / `承認` バッジ、連続 `health 200` 折りたたみ件数（`×N`）、および `/internal/approval-expired`（408）・期限付き自動承認・双方向承認結果の統一表示を追加しました。
- **SignPath Windows コード署名のリリース CI ゲートと独立テストワークフローを追加**：`.github/workflows/release.yml` にリポジトリ変数で制御する SignPath Authenticode 署名と Tauri `.sig` 再署名手順を組み込み（正式証明書取得前は既定オフでリリースを阻害せず、本番リリースでの `test-signing` 使用も防止）、あわせてリリースを作成せずに `test-signing` を単独検証できる手動実行ワークフロー `.github/workflows/signpath-test.yml` を追加しました。
  - SignPath 有効時は未署名の `MuseLink-<version>-windows-x64-setup.exe` のみを送信し、`Get-AuthenticodeSignature` と SHA256 変化を検証したうえで `tauri signer sign --app-version` により Minisign `.sig` を再生成してから `windows-assets` のアップロードとビルド来歴証明（Attestation）を行います。

## [v0.5.1] - 2026-12-04

### セキュリティ強化
- **未認証承認ステートの最小化、「リモート画面のみ」のローカル許可抑止、および公開トンネル＋PIN 未設定の警告追加**：未認証時の `GET /approval/api/state` は `{"authenticated": false}` のみを返し、ペアリング前にホスト名やモードを露出しません。「リモート画面のみ」モードでは対象 PC 側からのコマンド許可を実際に無効化（閲覧・拒否のみ可）し、誤操作を防ぎます。公開 HTTPS トンネル上でリモート承認を有効化しつつ高リスク確認 PIN が未設定の場合、「接続」および「ファイル権限 → リモート承認」に警告バナーと「PIN を設定」「Serve に切替」直通ボタンを表示します。
  - ペアリングロック時の HTTP 429 応答に `retry_after_sec` を追加して Web 画面で残り秒数を表示。拒否された `decide` 試行（404）および承認カードのタイムアウト失効を監査ログへ記録し（失効レコードには `actor = "expired"` と作成・失効時刻を明記）、外部応答は一貫して 404 を維持します。
  - レベル 3（完全許可）で 4 時間を超える時間指定時はデスクトップ・Web 両方で時間数の再入力確認を必須化し、4 言語 README に「Tailscale Serve 内網＋PIN」の推奨構成を明記しました。`service.rs` と `approval-dialog.tsx` で `remote_only` 有効時のローカル `allow_once` / `allow_session` をブロック（緊急拒否は維持）します。
- **推移的依存 `cookie` を `0.18.3` へ更新してセキュリティアドバイザリに対応**（[#22](https://github.com/Aenvo/MuseLink/issues/22) · [@ujjwalD16](https://github.com/ujjwalD16) 報告）：`Cargo.lock` の Tauri 推移的依存 `cookie` を `0.18.2` から `0.18.3` へ更新し、GHSA-8wcq-xq25-7fhm / RUSTSEC-2026-0594 を解消しました。
  - あわせて報告された Linux GTK3 依存の `glib 0.18.5`（RUSTSEC-2024-0429）も確認済みです。Tauri 2.x 上流の GTK3 バインディング（`gtk 0.18` / `webkit2gtk 2.0`）により現時点では `0.20` へ単独更新できませんが、Windows・macOS ビルドには含まれず、MuseLink は対象となる `glib::VariantStrIter` を呼び出していません。
- **オープンソースコード署名ポリシーを追加**（[#21](https://github.com/Aenvo/MuseLink/pull/21)）：`CODE_SIGNING_POLICY.md` を追加し、4 言語すべての README からリンクしました。

### 不具合修正・改善
- **新規トークンダイアログのボタン配置・コピー表示を修正し、端末一覧余白・セッションページング・接続手順を改善**：新規トークン作成ダイアログの主ボタンを「接続手順をコピー」、副ボタンを「トークンを安全にコピー」へ入れ替え、コピー時のフィードバック欠如とトークンコピー後も「コピー済み」表示が残る不具合を修正しました。「リモート承認端末」一覧の上部余白欠落を修正し、リモート承認 Web 画面のブラウザー言語自動判定（その他は英語）、4 時間フォルダー許可の「期限切れ」表示とページング、および複数トークン名衝突防止・Tailscale Serve 初回検証ガイドを追加しました。
  - `agent-connection.tsx` に接続手順コピー時のトースト通知、ダイアログ内フォーカストラップ対応のフォールバック、2 秒後の自動リセット、およびトークンコピー・ダイアログ閉鎖時の即時状態クリアを追加。`agent-setup.ts` の 4 言語接続手順に別トークン使用中の同名コネクタ上書き防止ルールと Tailscale Serve 初回疎通確認ガイドを追加しました。
  - `remote-approval-panel.tsx` の区切り線と `py-4` 余白を統一し、`remote_approval_api.rs` は `400 {"error":"invalid_decision","allowed":["deny","allow_once","allow_session"]}` を返却。R7（無効時 404・`remote_only` ローカル許可抑止）、R8（クロストークン緊急停止の分離）、およびリモート承認経由での機密環境変数除去の回帰テストを追加しました。

## [v0.5.0] - 2026-12-03

### 新機能
- **クロスデバイス リモートコマンド承認コンソール**：Windows の「ファイル権限」で有効化すると、別の PC やスマートフォンのブラウザーから独立した `/approval` 画面でコマンドを承認でき、「リモート優先 / リモートのみ / 両方同時通知」のルーティング、3 分間有効なワンタイムペアリングコード、任意の独立承認 PIN に対応しました。
  - 既存の HTTPS トンネル（Tailscale Serve の Tailnet 限定・Tailscale Funnel・Cloudflare 名前付きトンネル）上に `/approval` をマウントし、既定はオフ（404）です。`Authorization` ヘッダー付きリクエストを拒否して Muse `agent-token` と完全分離し、`HttpOnly; SameSite=Strict` セッション Cookie（`mas_`）と `X-MuseLink-CSRF` で保護します。`remote-approval.json` にはソルト付きハッシュと 10 万回反復 PIN ハッシュのみ保存します（機密パス保護および `mas_` ログ伏せ字対象）。
  - リアルタイム・ロングポーリング（`/approval/api/poll`＋6 秒の再接続猶予）で承認待ち・直近 30 件の実行履歴（Web コンソールでは 5 件ごとにページ分割）・4 時間セッション・期限付き自動承認を同期し、単一 Muse トークンの L1 緊急無効化を提供します（対象 PC の許可フォルダー範囲をリモートから拡大することはできません）。デスクトップ・Web 共通で承認タイムアウトを 3 分（180 秒）へ統一し、4 言語の接続手順を更新しました。
- **段階別の期限付き自動承認と読み取り専用診断の緩和**：「レベル 2・サンドボックス内」および「レベル 3・高リスク完全自動」（15 / 30 / 60 分プリセットまたは最大 24 時間の時間指定）を追加し、構造化リスク警告・免責確認ダイアログ、両端の常駐カウントダウン警告バナー、ワンクリック「取り消して中断」を備えました。あわせて純粋な読み取り専用 Windows 診断コマンドをセッション確認へ緩和しました。
  - `exec_policy.rs` で読み取り専用の `sc query`/`qc`・`reg query`・`wevtutil qe`/`gl`/`el`・`driverquery`・`systeminfo` および読み取り専用 PowerShell レジストリ参照を `RiskTier::Session`（`system_diag_readonly` タグ）とし、変更・エクスポート・複数コマンド連結は引き続き `Always` を維持します。
  - 期限付き自動承認は Muse トークン単位・メモリ限定（再起動・接続一時停止・コマンド実行オフ・トークン無効化で即消去）で、レベル 2 では高リスク・非サンドボックス・難読化・ダウンロード即実行を引き続き手動確認とし、レベル 3 は期限内に対象トークンの全コマンドを自動承認しつつ完全な監査ログを記録します。デスクトップとリモート承認画面の 4 言語対応およびトレイツールチップ連動を実装しました。

### 不具合修正と改善
- **アップデート後に初回設定ガイドが再表示され、接続ページから閉じても右下が消えない不具合を修正**：「接続」ページで「ガイドを閉じる」をクリックすると右下のフローティングガイドが完全に非表示となり復元フラグも消去されます。設定が未完了の場合はボタンが「設定ガイドを続ける」に切り替わり、すでに接続済みのデバイスでは再起動・更新後に再表示されなくなります。
  - `App.tsx` に `"hidden"` 状態と `dismissGuide()` を追加し、Muse 接続済み環境では残留した `localStorage` 復元フラグを自動消去するよう改善しました。`connection.tsx`・`overview.tsx` および `messages.ts` の 4 言語に「設定ガイドを続ける」状態を追加しました。
- **日本語ローカライズの品質改善**（[#20](https://github.com/Aenvo/MuseLink/pull/20) · [@ozekimasaki](https://github.com/ozekimasaki)）：日本語 UI のフォントスタックをロケール対応に修正し、中国語由来の「本機」表記とコネクタ名「Muse 本機ファイル」を自然な日本語に改め、README.ja.md の技術記述を英語版・実装と一致させました。
  - `index.css` に `:lang(ja)` / `:lang(ko)` 別のフォントスタックを追加し、Windows で日本語・韓国語が Microsoft YaHei の中国語字形で表示される問題を修正しました。
  - `agent-setup.ts` のコネクタ表示名を「Muse ローカルファイル」（英語: Muse Local Files）に統一。`messages.ts` 日本語カタログの「本機」7 件を「このコンピューター」に修正し、翻訳調の表現を調整、Tailscale のサインイン用語を「サインイン」に統一しました。
  - `README.ja.md` に SHA-256 派生ワークスペース SID、Windows JobObject 経由の管理下子プロセス回収、4 MiB チャンク推奨のトンネル安定性理由を補完しました。

## [v0.4.1] - 2026-12-01

### 新機能
- **韓国語（한국어）UI およびドキュメント対応を追加**（[#19](https://github.com/Aenvo/MuseLink/pull/19) · ネイティブ校正 [@mingyu_wtf](https://x.com/mingyu_wtf)）：「設定 → 一般 → 表示言語」から韓国語を選択できるようになり、OS ロケールが韓国語の場合は自動選択され、韓国語版の README・変更履歴も同期収録されました。
  - フロントエンド（`i18n.tsx`・`messages.ts`・`agent-setup.ts`・`settings.tsx`・`logs.tsx`・`changelog-dialog.tsx`）と Rust 側（`profile.rs`・`tray.rs`・`lib.rs`・`updater.rs`）に `ko` ロケールを組み込み、`README.ko.md`・`CHANGELOG.ko.md` を追加するとともに `generate-release-notes.ps1` の韓国語優先度と macOS 案内を整備しました。
  - 韓国語ネイティブ校正で全 911 件の UI 文言と主要 7 画面を確認し、266 件を改善しました。説明・通知は `~합니다`、依頼は `~해 주세요`、確認は `~하시겠습니까?` に統一し、硬い印象の `~하십시오` 91 件を置き換え、「選択したフォルダーを開けません」「Cloudflare エッジに接続しました」などの誤訳を修正、`메인 창`・`일시 중지`・`데스크톱`・`인덱스` などの用語を統一しました。

### 不具合修正と改善
- **Linux AppImage のファイル名標準化と AppImageUpdate（`.zsync`）対応**：Linux AppImage の公開ファイル名を `MuseLink-<version>-x86_64.AppImage` に改め、標準の `gh-releases-zsync` 更新情報を埋め込むとともに `.zsync` ファイルを同時配布するようにしました。
  - `.github/workflows/release.yml`・`generate-updater-manifest.ps1`・`generate-release-notes.ps1` および各言語 `README*.md` を更新し、`.upd_info` セクションの検証／埋め込み後に Minisign `.sig` を整合させたうえで `MuseLink-<version>-x86_64.AppImage.zsync` を生成し、`SHA256SUMS.txt` とリリース資産へ追加しました。

## [v0.4.0] - 2026-11-30

### 新機能
- **複数 Muse 向けの個別専用トークン、細かな権限絞り込み、Muse 名の自動同期**（[#5](https://github.com/Aenvo/MuseLink/issues/5) を解決）：1 台のホストで複数の Muse にそれぞれ独立した専用トークンを発行し、操作・フォルダー範囲の個別制限、他クライアントへ影響しない個別の有効化／ローテーション／取り消し、`POST /agent/v1/client/identity` による Muse 名同期（AI が変更できないローカルメモと併用）に対応しました。
  - **ハッシュのみ保存と初回接続前のメモリ一時コピー**：`core/agent_tokens.rs` と `agent-tokens.json`（機密パス保護および Unix `0600` 権限保護対象）を追加し、ディスクには SHA-256 ハッシュと伏せ字ヒント（`mfa_ab12…xy89`）のみ保存します。新規作成または個別ローテーションした平文はプロセス内メモリのみに一時保持され（ディスクへは書き込まれません）、Muse が初回接続するかアプリを再起動するまでは一覧から「トークンをコピー」してプライバシー保護クリップボードへコピーできます。従来の平文 `agent-token` は起動時に自動でハッシュ保存へ移行して旧ファイルを削除するため既存接続は切れません。ヘルスチェックには `GET /agent/v1/health` のみ許可する 30 秒間のメモリ限定プローブ資格情報を使用します。
  - **権限の積集合・ツリー型フォルダー選択・トークン単位のコマンド実行分離**：各トークンで全体のファイル権限を上限として `search` / `read` / `write` / `exec`（全体でオフの項目は無効化＋ホバーツールチップ表示）および許可済みフォルダー／サブフォルダーのツリー選択（パスをクリックしてファイルマネージャー／Finder で開く機能付き）を設定でき、`/agent/v1/roots`・`locations/desktop`・ファイル読み書き・検索（スコープ別キャッシュ分離）へ反映されます。コマンドジョブ、承認ダイアログ（Muse 名・改ざん不可のローカルメモ・旧名注意・クリック可能な対象ディレクトリ・コマンドコピーボタン・「このプロジェクトを一時許可」のツールチップを表示）、セッション許可は `token_id` ごとに分離され、1 つのトークンを停止・ローテーション・取り消しても他の Muse には影響しません。
  - **Muse 名同期と監査の呼び出し元識別**：制御文字・BiDi 偽装文字を拒否し毎分 5 回に制限する `POST /agent/v1/client/identity` を追加し、各トークンの実効権限に合わせて動的に組み立てる接続手順に初回同期と改名時の確認ルールを組み込みました。監査ログおよび CSV エクスポートに `token_name` / `token_id` と承認主体予約フィールドを追加し、「接続」のトークン一覧管理と「設定 → データ」からの導線を 3 言語で整備しました。

## [v0.3.4] - 2026-11-29

### 新機能
- **macOS の Spotlight 高速ファイル検索と自動フォールバック**（[#17](https://github.com/Aenvo/MuseLink/pull/17) · [@Acrabxie](https://github.com/Acrabxie)）：macOS では許可済みフォルダーに限定したシステム標準 Spotlight（`/usr/bin/mdfind`）検索を優先し、未インデックスのフォルダーや候補上限超過時は内蔵ディレクトリ走査インデックスへ自動フォールバックします。
  - `core/spotlight.rs` を追加して `search.rs`・`access_runtime.rs`（`search_spotlight`、`sp-` カーソル）へ統合しました。標準出力の並列読み取りによるパイプ詰まり防止、キャンセル・タイムアウト中断、引用符とワイルドカードのエスケープ、`OsStr` による非破壊パス復元、大文字小文字区別ボリュームでの厳密重複排除、およびキャッシュ付きのサンプル到達検証により、未インデックス領域で空結果が誤返却される問題を防ぎます。
  - macOS の「設定 → データ」で準備完了時に「Spotlight インデックスの準備ができました」を表示するよう 3 言語を同期し、Windows 以外で `open_tool_setup("everything")` を呼んだ際の案内も整備しました。
- **Agent 書き込みの条件付きバージョン検証を追加**：一括 JSON 読み取りおよび書き込み応答で内容ハッシュ `edit_version` を返すようになり、書き込み時に `if_version` を指定することで同一インスタンス内の同時編集による上書きを防げます。
  - `/agent/v1/read`（一括 JSON）と `/agent/v1/write` の成功応答に `sha256-...` 形式の `edit_version` を追加しました。`if_version` 指定時はインスタンス内の `file_commits` 排他ロックのもとで実ファイルハッシュ（16 進大文字小文字を区別せず）を検証し、不一致またはファイル不在なら HTTP 412 を返します（`null` は無条件書き込み、不正形式は HTTP 400）。3 言語の Muse 接続手順も更新しました。

### 不具合修正と改善
- **Tailscale 診断情報の強化、Unix パス仕様の適正化、macOS CI カバレッジ拡充**（[#17](https://github.com/Aenvo/MuseLink/pull/17) · [@Acrabxie](https://github.com/Acrabxie)）：Tailscale の設定解析・実行エラーに使用バイナリパス・出力抜粋・複数行メッセージ（Funnel の初回認証リンクを含む）を表示するようにし、Unix 環境で正当なファイル名とシンボリックリンク脱出テストを整備し、CI で macOS Universal の両アーキテクチャを検証します。
  - `tunnel.rs` でエラー時に標準エラー（空の場合は標準出力）から最大 3 行を保持し、JSON 解析失敗時に実行ファイルパスと出力抜粋を添付しつつ、公式 `Tailscale.app` と Homebrew CLI の検出を維持して `~/.local/bin` 候補を追加しました。
  - `path_guard.rs` でバックスラッシュ区切り・ドライブ/UNC・ADS コロン・末尾ドット/空白・Windows 予約デバイス名を Windows 限定とし、`api.rs` で macOS / Linux 向け `symlink_escape` テストを有効化。`build.rs` に `icons/icon.icns` 監視を追加し、`.github/workflows/windows.yml` の macOS ジョブで `aarch64-apple-darwin` と `x86_64-apple-darwin` の `cargo check` を実行するようにしました。
- **接続障害時の継続リトライ復旧と Cloudflare エッジ接続診断を改善**：一時的な障害では 5 回で諦めずバックオフしながら再試行を続け、ポートや転送設定の競合時は「今すぐ再試行」から手動復帰でき、Cloudflare 名前付きトンネルでは実際のエッジ接続状態とエラー分類を確認できます。
  - スーパーバイザーの 5 回リトライ上限を撤廃し、`15s → 30s → 60s → 120s` の上限付きバックオフへ変更。ポート／設定競合（`Health::Conflict` で自動再試行を停止）と一時障害を区別し、メンテナンス中・終了中の `toggle(true)` を適切に拒否します。
  - 管理下の `cloudflared` を `--loglevel info --metrics 127.0.0.1:0` で起動し、起動直後に短時間待機してからローカル `/ready`（`readyConnections > 0`）を検証。DNS・エッジ・オリジン接続エラーの分類と時刻のみを保持し（生ログは記録せず）、異常終了後の自動再起動時もエッジ復旧まで直前の診断を保持します。「接続」画面にプロセス状態・エッジ接続・本機検証時刻・「今すぐ再試行」を整備しました。
- **認証済み軽量ヘルスチェックの分離**：ローカル帰属確認とエンドポイント検証を固定サイズの専用ヘルスチェックへ切り替え、許可フォルダー数が増えても応答サイズ上限で失敗しないようにしました。
  - `GET /agent/v1/health`（`{"ok": true, "version": "1"}`）と旧版向け `GET /api/health?compact=1` を追加し、`probe_owned_agent_api`・`probe_owned_api`・`test_public_connection` を切り替えました（監査ログへは引き続き記録し、ファイル活動カウントには加算しません）。
- **クロスプラットフォーム初期設定ガイド・ホスト名提案・コマンド実行のプラットフォーム制御**：macOS / Linux でもホスト名を自動提案して OS 別の Tailscale ヘルプを開けるようになり、コマンド実行は Windows かつ読み書き可能な許可範囲がある場合のみ Muse へ案内します。
  - Unix 環境で `libc::gethostname` から既定デバイス名を提案し、`open_tool_setup` に Linux 向け Tailscale ダウンロード／導入ガイド URL を追加。初期設定ガイドの Windows 固定文言を Funnel / Serve / Cloudflare に合わせた案内へ改めました。
  - `ExecRuntime::available` とスナップショットの `exec_supported` / `exec_available`（ユーザー設定トグルの `exec_enabled` と明確に分離）を追加し、`GET /agent/v1/roots` に `exec` フィールドを付与。Windows 以外では旧設定を無効化し `set_exec_enabled(true)` を拒否します。
- **大文字小文字を区別するボリュームでのフォルダー識別重複チェック**：フォルダー選択時にパスの小文字化比較ではなくファイルシステム上の識別情報で重複判定するよう改め、`Project` と `project` を個別に許可できるようにしました。
  - `core/handle` に一時的な `(volume, object)` ディレクトリ識別子を追加し、`pick_directory` で同一フォルダー再選択時に既存のパス表記を維持するとともに、`AccessRuntime::validate` で同一フォルダーを指す重複別名を拒否します（設定ファイル形式の変更なし）。
- **起動時の自動アップデート確認が途中でキャンセルされ新バージョン通知が表示されない不具合を修正**：macOS / Windows / Linux の全プラットフォームで起動時に自動で最新リリースを確認して通知するようになり、トレイ常駐中やスリープ／オフライン復帰後もクールダウン周期に従って再確認します。
  - フロントエンドの `useUpdater` が `snapshot` 全体へ依存したまま 4 秒タイマー実行前に `autoChecked` を立てていた競合を修正（起動直後の `bridge-snapshot` 通知や 1.5 秒のインデックスポーリングでクリーンアップが走り、タイマーが破棄されて初回確認が永久にスキップされていました）。
  - 純粋関数のスケジュール制御（`updater-schedule.ts`）を切り出し、ウィンドウ表示状態・クールダウン（成功後 6 時間／サイレント失敗後 10 分）・`online` 復帰再試行・フォーカス復帰確認を統合。トレイ格納中はタイマーを動かさず、サイレント確認失敗で既知の更新通知を消去せず、サイレント確認中の手動「アップデートを確認」は進行中リクエストを再利用して手動フィードバックへ昇格します。
  - 上部ナビゲーションの「このアプリについて」タブに新バージョン通知ドットを追加し、`updater.rs` に非 200 ステータス・読取中断・マニフェスト解析失敗の警告ログと、開発ビルド限定のクロスプラットフォーム検証用 `auto_update_check_enabled` フラグ（本番ビルドでは無効化）を整備しました。

### セキュリティと安定性の強化
- **ファイル権限縮小時のコマンド即時停止と起動前再検証**（[#18](https://github.com/Aenvo/MuseLink/pull/18)）：ファイル権限を縮小して保存すると、権限を失ったプロジェクトの承認待ち・セッション許可・実行中コマンド（子プロセスツリーを含む）が即座に停止し、他の許可済みプロジェクトはそのまま継続します。
  - `AccessRuntime::save_and_reconcile` の書き込みロック内で `ExecRuntime::reconcile_access` を同期実行し、`run_process` のプロセス起動直前まで `legacy_requests` 読み取りロックを保持して再検証することで、承認から起動までの競合を解消しました。機密な書き込み保護ディレクトリに対する `Operation::Write` 判定もあわせて厳格化しています。
- **Linux / macOS の認証情報ディレクトリとトークンファイルの権限を強化**（[#18](https://github.com/Aenvo/MuseLink/pull/18)）：Unix 環境で専用ディレクトリ `~/.muse-bridge` を `0700`、トークンファイルを `0600` の所有者限定権限で保護し、既存環境もトークン値を変えずに読み込み時に自動移行します。
  - `core/token/private.rs` を追加し、`O_DIRECTORY | O_NOFOLLOW`・`openat` / `renameat`・UID および `nlink == 1` 検証によってシンボリックリンク・ハードリンク・他ユーザー所有のファイルを拒否します。macOS では拡張 ACL が付与されている場合に除去（ACL 非対応ボリュームでは安全にスキップ）し、`agent-token` 読み込み失敗時は旧 API 移行へフォールバックせず起動をブロックします。
- **手動構成および外部変更された Tailscale Serve / Funnel 転送を保護**（[#18](https://github.com/Aenvo/MuseLink/pull/18)）：既存の手動マッピングを借用している場合、一時停止や終了時はローカル API のみ停止し、手動設定や外部で変更された転送ルールを削除せず保持します。
  - トンネル所有状態を `Borrowed` と `Created(mapping)` に分離して `tunnel-owner-v2.json` へ保存（旧 `tunnel-owner.json` は自動削除の根拠にしません）。`stop()` はアプリ作成時のスナップショットと完全一致する場合のみ `off` を実行し、借用または外部変更により保持した際は明確な通知を表示します。
- **旧 `/api/write` で文字列 `content` の明示指定を必須化**（[#18](https://github.com/Aenvo/MuseLink/pull/18)）：`content` を欠くリクエストは HTTP 400 で拒否して元のファイルを保持し、意図しない 0 バイト切り詰めを防ぎます（空ファイルを書く場合は `"content": ""` を指定してください）。
- **リリースワークフローを検証済みの同一タグコミットへ固定**（[#18](https://github.com/Aenvo/MuseLink/pull/18)）：タグ push と手動実行の双方でタグ・3 つのマニフェストのバージョン・多言語変更履歴を事前検証し、すべてのプラットフォーム成果物・更新マニフェスト・リリースノートを同一コミットから生成します。
  - `muse-connector/scripts/resolve-release-source.ps1` と回帰テスト `muse-connector/tests/release_source.py` を追加し、`generate-release-notes.ps1` のリンク先を検証済みコミット SHA に固定しました。あわせて CI（`.github/workflows/windows.yml`）に Linux / macOS の Rust テストとリリース元検証テストを追加しています。

## [v0.3.3] - 2026-11-28

### 改善と新機能
- **Tailscale Serve（Tailnet 内のみ・非公開）接続方式と HTTPS ポート設定を追加**：Muse 側と接続先が同一 Tailnet にある場合、「接続」から Tailscale Serve を選ぶだけでインターネットへ公開せず HTTPS 転送を自動管理でき、ポート 443 が他サービスで使用中の場合も別ポートへ変更できます。
  - `tailscale_serve` プロバイダーと `https_port` 設定（`tunnel.rs`、`profile.rs`、`service.rs`）を追加：Tailscale Funnel は `443`（既定）・`8443`・`10000`、Tailscale Serve は `443`・`8443`・`10000` および任意のポート（`1–65535`）に対応します。選択したポート単位で `--https=<port>` の起動・停止と排他チェックを行い、別ポートのサービスに影響を与えず、手動構成済みの同一ポート `tailscale serve` もそのまま引き継ぎます（443 はポート省略、その他は `:port` を保持）。
  - **誤公開を防ぐ双方向ガード**：`Tailscale Funnel` モードで選択ポートに同一ローカルポート向けの `tailscale serve` 設定を検出した場合は、自動で公開 Funnel へ昇格させず切り替えを案内します。逆に `Tailscale Serve` モードでも、そのポートで公開 Funnel が有効な場合は非公開モードとしての引き継ぎを拒否します。
  - 「接続」画面に HTTPS ポート選択、常時表示のプロバイダー説明、Tailnet 内接続ガイドカード（MagicDNS / HTTPS Certificates のツールチップと Tailscale DNS 管理画面へのリンク付き）を追加し、概要・初回設定ガイド・接続テストの 3 言語文言を統一しました。

### セキュリティと安定性の強化
- **コマンド承認における難読化フラグとダウンロード＆即時実行（download cradle）の検知を強化**（[#15](https://github.com/Aenvo/MuseLink/pull/15) · [@KammyAugust11](https://github.com/KammyAugust11)）：PowerShell の `-EncodedCommand` 省略形およびダウンロード内容を直接実行するパターンを検知し、セッション許可ではなく常に単回承認を必須化しました。
  - `-ec` および長めの `-EncodedCommand` 前方一致（`-enc`・`-enco` など）を常時検知しつつ、短い省略形（`-e`・`-en`）は `powershell` / `pwsh` 呼び出しの引数に限定し、`pip install -e .`・`rg -e`・`node -e` などの通常の開発コマンドの誤検知を防ぎました。
  - 新規リスクタグ `download_cradle` と 3 言語の承認ダイアログ表示を追加し、`Net.WebClient`（`DownloadString` / `DownloadData` / `DownloadFile`）や `Invoke-WebRequest` / `iwr` / `Invoke-RestMethod` / `irm` / `curl` / `wget` と `iex`・インタプリターへのパイプ実行を検知します（ファイルへの単純なダウンロードは影響を受けません）。
- **コマンド実行子プロセスから認証情報系の環境変数を既定で除去**（[#14](https://github.com/Aenvo/MuseLink/pull/14) · [@KammyAugust11](https://github.com/KammyAugust11)）：サンドボックス子プロセスの環境構築時に、一般的なサードパーティ製トークンやシークレット系の環境変数を自動で除外し、ホスト環境の認証情報が実行コマンドから読み取られるのを防ぎます。
  - プラットフォーム非依存の `core/env_scrub.rs` を追加して `sandbox.rs` の `build_clean_env` に組み込み、変数名のみを大文字・小文字区別なしで判定します（`GITHUB_TOKEN`・`AWS_SECRET_ACCESS_KEY`・`OPENAI_API_KEY` などの一覧と `TOKEN` / `SECRET` / `PASSWORD` / `PASSWD` / `API_KEY` / `APIKEY` / `PRIVATE_KEY` / `ACCESS_KEY` / `CREDENTIAL` を含む変数名を除外し、値は一切読み取り・記録しません。`PATH`・`SystemRoot`・`TEMP` などの必須変数は維持されます）。
- **リリース成果物にビルド来歴証明（Build Provenance Attestation）を追加**（[#16](https://github.com/Aenvo/MuseLink/pull/16) · [@KammyAugust11](https://github.com/KammyAugust11)）：リリースワークフローで Windows / Linux / macOS の各配布アセットに対する GitHub ビルド来歴証明を生成するようになり、ダウンロードしたバイナリが本リポジトリのソースコードから GitHub Actions 上でビルドされ、差し替えや改ざんが行われていないことを `gh attestation verify` で検証できるようになりました。

## [v0.3.2] - 2026-11-28

### 改善と新機能
- **初回起動時のシステム言語自動検出（中国語・日本語以外は英語を既定）**：初回起動時に OS の表示言語を自動判定し（簡体字・繁体字中国語は簡体字中国語、日本語は日本語、それ以外の言語環境は English を既定表示）、「設定 → 一般」で手動変更した後は選択した言語を固定保持します。
  - **3 プラットフォームのネイティブ言語取得**：Windows は `GetUserPreferredUILanguages` / `GetUserDefaultLocaleName`、macOS は `NSLocale.preferredLanguages`（Finder 起動時に `LANG` が未設定でも動作）、Linux は `LC_ALL` → `LC_MESSAGES` → `LANG` および `LANGUAGE`（`C` / `POSIX` 時は無視して英語へフォールバック）で判定します。
  - **初回セットアップ整合性と英語フォールバック統一**：自動検出結果は設定保存前には `desktop-state.json` へ先行書き込みせず `fresh_setup` フローを維持し、ウィンドウ初期タイトル・HTML 既定言語・スナップショット読込前フォールバック・Windows NSIS インストーラー既定フォールバックも英語基準に統一しました。
- **アプリ内変更履歴の階層表示と日本語ログのネイティブ対応**：「このアプリについて → 変更履歴 / リリースノート」はデフォルトで要点を簡潔に表示し、バージョンごとにワンクリックで詳細を展開できるようになりました。日本語 UI でも日本語の変更履歴を直接表示します。
  - `CHANGELOG.ja.md` を追加し、日本語 UI のアプリ内ダイアログおよび GitHub リンクでの英語フォールバックを解消しました。
  - CI・リリースワークフローをすべての `CHANGELOG*.md`・`README*.md` を自動検出する構成へ拡張し、言語間のバージョン整合性チェックと全言語リリースノートの自動生成に対応しました。

### セキュリティと安定性の強化
- **旧 `/api` 互換インターフェースを既定オフ化し、「設定 → 互換性」から必要に応じて有効化可能に**（[#10](https://github.com/Aenvo/MuseLink/pull/10) · [@KammyAugust11](https://github.com/KammyAugust11)）：新規インストールおよび `/agent/v1` 利用中の環境では既定で旧 `/api/*` を 404 として公開トークンの露出面を縮小し、旧 File Bridge のみを利用中の環境はアップグレード後も自動で互換性を維持します。
  - **既存ユーザーの精密移行と初回状態の保護**：`desktop-state.json` に `legacy_api_enabled` が未記録の場合、既存の `config.json`・`token` があり `agent-token` 未発行の旧 File Bridge 環境のみ自動でオンを維持します（`desktop-state.json` は先行作成しません）。新規の指定フォルダー設定では旧 `config.json` / `token` を生成しなくなりました。
  - **「設定 → 互換性」カードとライフサイクル整備**：「設定 → 互換性」に互換スイッチ（既存の旧設定または指定フォルダー権限がある場合のみ有効化でき、ドライブ全体モードへは拡張しません）と旧トークンのローテーション／フォルダー表示を追加。オフ時もローカルの旧トークンファイルは保持し、有効な接続面がなくなった場合は自動で接続を一時停止します。
  - **ヘルスチェック整合とレート制限・統計の一貫性**：無効化された `/api/*` は認証前に 404 を返してファイルアクティビティ統計を汚染せず、未認証レート制限は維持します。内蔵ヘルスチェックは Agent トークンがある場合に `/agent/v1/roots` の JSON 応答を検証し、旧サービスの引き継ぎ時は旧 API を自動で有効化（ロールバック時に復元）します。
- **デフォルトの認証情報保護範囲を拡大**（[#9](https://github.com/Aenvo/MuseLink/pull/9) · [@KammyAugust11](https://github.com/KammyAugust11)）：主要なクラウド・コンテナ認証情報フォルダやブラウザのログイン情報ストアをデフォルトで読み取り・検索・書き込みから保護し、ドライブ全体やホームディレクトリの許可時にも漏えいを防ぎます。
  - `.npmrc`・`.pypirc` を書き込み保護のみから全面保護へ引き上げ、`.docker`・`.kube`・`.azure`・gcloud 認証情報ディレクトリを追加しました。
  - 各プラットフォームのブラウザ認証情報ストアを保護対象に追加しました：Windows（Chrome / Edge の `User Data`・Firefox の `Profiles`）、macOS（既存の `~/Library/Keychains` に加え Application Support 配下の Chrome / Edge / Firefox）、Linux（`google-chrome` / `chromium` / `microsoft-edge`・`.mozilla/firefox`）。

## [v0.3.1] - 2026-11-27

### 不具合修正とクロスプラットフォーム対応
- **全プラットフォームで「専用トークンをコピー」が失敗する問題を修正**（[#12](https://github.com/Aenvo/MuseLink/pull/12)）：macOS のネイティブ秘密クリップボード、Linux のシステムクリップボード連携、Windows の競合リトライおよび詳細な失敗表示を実装しました。
  - **macOS ネイティブ秘密クリップボード**：AppKit の `NSPasteboard` に `org.nspasteboard.ConcealedType`・`org.nspasteboard.TransientType` と `CurrentHostOnly` を付与し、履歴ツールへの記録やユニバーサルクリップボード同期を防止しました。
  - **Linux クリップボード対応**：`wl-copy` / `xclip` / `xsel` の標準入力経由で安全に書き込み、コマンドライン引数へのトークン露出とバックグラウンドデーモンによるハングを防止しました。
  - **Windows クリップボードの安定性とプライバシー強化**：`OpenClipboard` に短いバックオフリトライを追加して一時占有による競合を緩和し、`ExcludeClipboardContentFromMonitorProcessing`・`CanIncludeInClipboardHistory`・`CanUploadClipboardData` を 4 バイト `DWORD(0)` 形式で統一しました。
  - **詳細な失敗原因の表示**：初回ガイドと接続カードで失敗原因を 3 言語表示し、「トークンファイルの場所を開く」フォールバック導線を維持しました。
- **macOS / Linux の「ローカルドライブ管理（フルアクセス）」で HTTP 403 になりデスクトップを読み取れない問題を修正**（[#12](https://github.com/Aenvo/MuseLink/pull/12)）：システムルート `/` の検出、Unix 機密パス保護、macOS プライバシー設定導線を整備しました。
  - **Unix ローカルルート検出と検証**：macOS / Linux の `fixed_local_roots()` で `root`（`/`）を返すようにし、エイリアス検証とドライブ選択 UI（「システムルート（/）」）を更新、空ルートマップをフェイルクローズ拒否して `/agent/v1/roots` と `/agent/v1/locations/desktop` の 403 を解消しました。
  - **macOS / Linux の機密パス保護と安全な検索除外境界**：macOS の `~/Library/Keychains` を全面保護し、システムディレクトリ・自動起動（`~/Library/LaunchAgents`・`~/.config/autostart`）・ログインシェル設定（`.zprofile` / `.zshenv` / `.bash_profile`）・`.app` バンドルをデフォルト書き込み保護にしました。バックグラウンド検索からは macOS の `/System`・`/Library`・`/Applications`・`/usr`・`/bin`・`/sbin`・`/private`・`~/Library`（iCloud や他アプリコンテナの TCC 確認連鎖を回避）・写真ライブラリ・`/dev`・非ローカル `/Volumes/*`、Linux の `/proc`・`/sys`・`/dev`・`/run` を除外しました（直接パス読み取りは可能）。
  - **macOS プライバシー権限（TCC）体験とエラー応答の改善**：インデックス前にデスクトップ・書類・ダウンロードを事前プローブし、「フルディスクアクセス設定を開く」ワンクリックボタンを追加。3 言語の接続手順表記を中立化し、`PermissionDenied` を操作案内付きの HTTP 403 にマッピングしました。
- **README の Windows サンドボックス境界記述を修正し 3 言語メタデータを同期**（[#11](https://github.com/Aenvo/MuseLink/pull/11) · [@KammyAugust11](https://github.com/KammyAugust11)）：サンドボックスのタイムアウト制御と `Everyone` / `RESTRICTED` SID の書き込み範囲の記述を正確化し、日英中のヘッダー・プラットフォームバッジ・パッケージメタデータを同期しました。

## [v0.3.0] - 2026-11-27

### 新機能
- **アプリ内自動更新と同期変更履歴ダイアログ**：起動時のサイレント確認、署名検証付きのワンクリック更新（Windows インストーラー版 & Linux AppImage）、アプリ内での変更履歴閲覧に対応しました。
  - **ワンクリック確認と再起動更新**：静的 `latest.json` とコンパイル時固定の Minisign 公開鍵で検証（レート制限のある REST API は不使用）。右下の通知カードと緑色の進捗バーで既存接続を保ったままダウンロードし、サービス（Windows 同梱 `Everything.exe` を含む）を安全に停止して自動再起動します。Windows ポータブル版・Linux `.deb`・macOS / ソースビルドも同じ `latest.json` で通知・詳細表示・直行リンクを提供します。
  - **アプリ内変更履歴ダイアログ**：「このアプリについて」に「変更履歴」「GitHub」「更新を確認」を配置し、同梱コピーで即時表示しつつバックグラウンドで GitHub 最新ログへ同期します。
  - **3 プラットフォーム自動リリースパイプライン**：`.github/workflows/release.yml` と `generate-updater-manifest.ps1` を追加し、`v*` タグで 3 プラットフォームのビルド・テストと `latest.json`・`SHA256SUMS.txt` 生成を自動化しました。
- **Linux および macOS（Apple Silicon & Intel）に対応**（[#3](https://github.com/Aenvo/MuseLink/pull/3)・[#7](https://github.com/Aenvo/MuseLink/pull/7) · [@eightman999](https://github.com/eightman999)、[#6](https://github.com/Aenvo/MuseLink/issues/6) を解決）：3 プラットフォームすべてでファイル API と Tailscale / Cloudflare トンネル設定が動作し、ビルド済みパッケージを提供します。
  - **Linux 対応**：ファイル API（検索 / 一覧 / 読み取り / 書き込み / フォルダ作成）とトンネル設定をカバーし、署名済み AppImage と `.deb` を提供します（ローカルコマンド実行は Windows 専用）。
  - **macOS 対応**：Universal `.dmg` / `.app.zip` を提供し、`Tailscale.app` と Homebrew を自動検出します。Apple 公証未実施のため初回起動時は「システム設定 → プライバシーとセキュリティ」で許可が必要です（ローカルコマンド実行は Windows 専用）。
- **日本語ローカライズ（`ja`）を追加**（[#8](https://github.com/Aenvo/MuseLink/pull/8) · [@eightman999](https://github.com/eightman999)）：UI 全体、システムトレイ、Muse 接続手順、日本語 README に対応し、「設定 → 一般」から切り替えられます。

## [v0.2.2] - 2026-11-27

### 改善と新機能
- **ファイル読み取り上限の引き上げ、チャンク読み取り・生バイナリ直接転送に対応**（[#4](https://github.com/Aenvo/MuseLink/issues/4) を解決）：単一ファイル上限を 10 MiB に拡大し、大容量ファイルや高解像度画像の高速・分割転送に対応しました。
  - **単一ファイル JSON 読み取り上限を 10 MiB に拡大**：書き込み上限と揃え、既存設定のまま高解像度画像を読み取れるようにしました。超過時はチャンク・`raw` 推奨値を含む HTTP `413` を返し、旧 `/api/read` は 2 MiB 互換を維持します。
  - **`offset` / `limit` チャンク読み取り（総サイズ上限なし）**：検証済み OS ハンドルから分割読み取り（JSON 標準 2 MiB・最大 4 MiB）し、`etag` と `if_match` / `If-Match` をサポート（途中変更時は HTTP `409`）。
  - **`raw=1` 生バイナリ直接転送**：Base64 の 33% 膨張を排除し（トンネル経由で実測約 40% 高速化、1 リクエスト最大 32 MiB、チャンク併用可）、`ETag` と `X-File-*` ヘッダーを返却します。
  - **Muse 接続手順を更新**：画像・バイナリは `raw=1` を優先し、大容量ファイルは分割リトライするよう案内を更新しました。

## [v0.2.1] - 2026-11-25

### 改善と新機能
- **デスクトップ UI の全面刷新と情報設計の再構築**：ビジュアルを統一し、接続・ファイル権限・ログ・設定の 4 画面構成を整理しました。
  - **コンポーネント刷新**：有効時の `Switch` を `#48C52C` グリーン＋白ノブに変更し、`Input`・`Select`・公開アドレス欄を透明アウトラインに統一、ログ検索欄に虫眼鏡アイコンを追加し危険操作を赤色で強調しました。
  - **接続ページと初回ガイド刷新**：上部に独立した「ガイド」カードを配置し、デバイス名を行内化、「Muse 接続手順」を接続ページ下部と初回ガイド Step 3 に整理しました。
  - **ファイル権限とログページの整理**：「権限を保存」をヘッダー右側へ移し、ログページは期間フィルターを含む 1 行バーと「同期を一時停止 / 再開」単一ボタンに集約しました。
  - **設定を「一般」と「データ」に再編成**：ローカルデータ、ファイルインデックス、ログ、トークン管理を「データ」に統合しました。
  - **起動とトレイ挙動の改善**：自動起動はデフォルトオフで `--autostart` によりトレイへサイレント起動、手動起動時は常にメインウィンドウを表示し、「閉じる時にトレイへ最小化」（デフォルトオン）を追加しました。
- **コマンド承認と実行状態のリアルタイムロングポーリング**：承認・拒否・完了時に即座に応答が返り、チャットで手動通知する必要がなくなりました。
  - `GET /agent/v1/exec/{job_id}` に `?wait_ms=`（デフォルト `0`、上限 `25000` ms、推奨 `20000` ms）を追加し、スロットやロックを占有せず非同期待機します。
  - 接続手順を継続ポーリング対応へ更新し、承認カウントダウン 0 秒時のボタン無効化による誤クリック防止を追加しました。
- **絞り込みログエクスポートとフォルダ直行**：範囲・結果・期間・キーワードで絞り込んだマスク済みログを `JSONL` / `CSV` で書き出せます。
  - 「設定 → データ → ログデータ」に「ログを消去」「ログをエクスポート」（UTF-8 BOM＋二重トークンマスキング）「フォルダを開く」（10 MiB ローテーションログ）を追加しました。
- **Cloudflare 一時トンネルを削除し MIT ライセンスを整備**：接続方式を Tailscale Funnel と Cloudflare 名前付きトンネルに集約しました。
  - 旧設定の `cloudflare_quick` は Tailscale Funnel へ自動フォールバックします。ルートに [LICENSE](LICENSE)（MIT）を追加し各メタデータと配布物へ同期しました。

### 不具合修正
- **孫プロセスがパイプを継承してジョブが `running` のまま停止する問題を修正**：メインコマンド終了直後に Windows `JobObject` で残留子プロセスツリーを回収し、EOF 待ちの永久ブロックを解消しました。

## [v0.2.0] - 2026-11-25

### 新機能
- **制御付きローカルコマンド実行（Windows・デフォルトオフ）**：許可済みプロジェクトサブディレクトリ内で、書き込み制限付きサンドボックスと承認ダイアログのもと開発ツールやシェルを実行できます。
  - 「ファイル権限 → Muse ファイルツール」に総スイッチとリスク確認を追加し、`/agent/v1/exec`・状態確認・キャンセル API を提供（ドライブルート直下は拒否）。
  - **ワークスペースごとの書き込み制限付きサンドボックス**：`CreateRestrictedToken(WRITE_RESTRICTED)` と正規パス SHA-256 由来の固有 SID により対象サブディレクトリと専用一時領域以外への書き込みを遮断し、`JobObject` のメモリ・プロセス数・タイムアウト制限とフェイルクローズを強制します。
  - **3 段階リスク分類と最前面承認ダイアログ**：読み取りや標準ビルド・テストは自動許可、初回シェル利用・依存変更・`git push` は 120 秒の承認ダイアログ（単発または 4 時間セッション許可）を表示し、機密パス・`..`・強制プッシュ・再帰削除・管理ツール・難読化スクリプト・`unsandboxed` は毎回単発承認を必須とします。
- **デバイス命名と名称変更レシート**（[#1](https://github.com/Aenvo/MuseLink/pull/1)）：複数 PC に固有のデバイス名を設定でき、名称変更手順と Muse 確認レシートを生成できます。
- **コマンド実行ログフィルターと変更履歴ボタン**：ログに「コマンド実行」フィルターを、「このアプリについて」に「変更履歴」ボタンを追加しました。

### セキュリティと安定性の強化
- **ハンドルベースのファイル検証と機密パス保護**（[#2](https://github.com/Aenvo/MuseLink/pull/2)）：OS ハンドルで実パスと属性を再検証してシンボリックリンク脱出・TOCTOU 差し替えを防御し、認証情報とシステムパスをデフォルト保護します。
  - `~/.muse-bridge`・`~/.ssh`・`~/.aws`・`~/.gnupg` をデフォルト遮断し、システムディレクトリ・スタートアップ・シェルプロファイル・`.gitconfig`・アプリディレクトリを書き込み保護にしました。
  - `Everything.exe`・`cloudflared`・コマンド子プロセスを Windows `JobObject` で管理し終了時に一括回収します。
  - `mfa_` トークンのログマスキング、モード切替時の権限保持、Base64 書き込み 10 MiB 検証修正、CSP 厳格化、`RUSTSEC-2026-0592` 対応、機能オフ時の HTTP 403 `exec_disabled` を整備しました。

### エンジニアリングとテスト
- **Windows GitHub Actions CI を追加**：フォーマット、フロントエンドビルド、Rust テスト、シンボリックリンク脱出テスト、Windows カーネルサンドボックステストを自動化しました。

## [v0.1.0] - 2026-11-24

### 初回リリース
- **初回ガイドとファイル権限設定**：特定フォルダまたは固定ドライブの許可とバックグラウンドの Everything ファイル名インデックス構築に対応しました。
- **Muse 専用トークンとファイル API**：独立した `/agent/v1` と `agent-token`（発行・コピー・場所を開く・ローテーション・失効）で検索・一覧・読み取り・書き込み・フォルダ作成をサポートしました。
- **公開トンネル・トレイ管理・Windows 配布**：Tailscale Funnel 標準対応（Cloudflare トンネル対応）、システムトレイ操作、アクセスログ、中英 UI、ポータブル ZIP / NSIS インストーラーを提供しました。
