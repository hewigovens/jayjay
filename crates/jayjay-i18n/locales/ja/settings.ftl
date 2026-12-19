settings-window-title = JayJay 設定
settings-page-appearance = 外観
settings-page-fonts = フォント
settings-page-diff = 差分とファイル
settings-page-workflow = ワークフロー
settings-page-integrations = 連携
settings-page-jujutsu = Jujutsu
settings-page-data-privacy = データとプライバシー
settings-page-about = 情報
settings-search = 検索

settings-appearance-system = システム
settings-appearance-light = ライト
settings-appearance-dark = ダーク
settings-language = 言語
settings-language-system = システム
settings-language-detail = 一部のシステム メニューとアップデートのダイアログは再起動後に切り替わります。
settings-language-relaunch = 再起動
settings-colors = カラー
settings-theme = テーマ
settings-light-theme = ライト テーマ
settings-dark-theme = ダーク テーマ
settings-theme-used-light = アプリがライト表示のときに使用します。
settings-theme-used-dark = アプリがダーク表示のときに使用します。
settings-wallpaper-tint = ウインドウの背景に壁紙の色合いを付ける
settings-wallpaper-tint-detail = ダーク モードで macOS の壁紙による色付けを許可します。オフにすると、フラットでニュートラルな背景になります。
settings-wallpaper-tint-unavailable = 壁紙による色付けは { $theme } テーマで使用できます。

settings-interface-font = インターフェイスのフォント
settings-code-font = コードのフォント
settings-code-font-detail = 差分、エディター、revset、ID に使用します。
settings-font-zoom-hint = { $zoom_in } または { $zoom_out } でインターフェイスとコードのフォント サイズを変更し、{ $reset_zoom } でリセットします。
settings-font-family = ファミリー
settings-font-size = サイズ
settings-font-points = { NUMBER($size) } pt
settings-font-system = システム
settings-font-system-mono = システム等幅
settings-font-system-default = システムのデフォルト
settings-font-not-installed = { $family } はインストールされていないため、{ $fallback } を使用しています。
settings-my-fonts = マイ フォント
settings-coding-fonts = コーディング用フォント
settings-other-monospaced = その他の等幅フォント
settings-line-spacing = 行間
settings-ligatures = リガチャ
settings-ligatures-unavailable = { $family } にはリガチャがありません。
settings-system-font = システム フォント
settings-reset-fonts = フォントをリセット

settings-display = 表示
settings-side-by-side = 左右並べて差分を表示
settings-show-all-file-diffs = すべてのファイルの差分を 1 つのリストに表示
settings-syntax-aware-diff = 構文を考慮した差分
settings-ignore-whitespace = 空白の変更を無視
settings-tree-view = ファイルをツリー表示
settings-hide-reviewed = レビュー済みのファイルを隠す
settings-auto-expand = 説明を自動的に展開
settings-lfs-and-submodules = Git LFS とサブモジュール
settings-hide-lfs = Git LFS 管理ファイルを隠す
settings-show-submodule-changes = Git サブモジュールの変更を表示

settings-confirmations = 確認
settings-confirm-abandon = チェンジを破棄する前に確認
settings-confirm-workspace-delete = ワークスペースを削除する前に確認
settings-confirm-drag-rebase = ドラッグでのリベースを確認

settings-remotes = リモート
settings-check-remote-updates = リモートの更新を確認
settings-check-remote-updates-detail = 追跡中のブックマークがリモートで変更されると、プルに印を付けます。リモートへの問い合わせはリポジトリのウインドウに戻ったときだけで、多くても 10 分に 1 回です。自動でフェッチすることはありません。

settings-notifications = 通知
settings-notify-background-events = バックグラウンドで通知
settings-notify-background-events-detail = 開いているリポジトリのウインドウでリモートの更新をバックグラウンド確認し、ウインドウが非アクティブなときに macOS 通知を送ります。
settings-notifications-disabled-in-system = システム設定で JayJay の通知がオフになっています。
settings-open-system-settings = システム設定を開く

settings-coding-agents = コーディングエージェント
settings-agent-skill = コーディングエージェントと連携
settings-agent-skill-detail = JayJay スキルをインストールしてレビューノートとレビューマークを操作できます。
settings-agent-skill-agents = Claude Code、Codex、Cursor に JayJay の使い方を教えます。すべてのプロジェクトに適用されます。
settings-agent-skill-cli = このスキルには jayjay コマンドが必要です。下の「バージョン管理」でインストールしてください。
settings-agent-skill-repair = インストールを更新
settings-agent-skill-conflict = カスタムまたは編集済みのスキルが { $path } にすでにあります。JayJay スキルをインストールする前に移動してください。
settings-mcp-server = MCP サーバー
settings-mcp-server-detail = コマンドラインではなく MCP で接続するエージェント向けです。
settings-mcp-copy-setup = セットアップをコピー
settings-mcp-copied-command = コピーしました。ターミナルで実行してください。
settings-mcp-copied-config = コピーしました。{ $file } に追加してください。

settings-applications = アプリケーション
settings-editor = エディター
settings-terminal = ターミナル
settings-command = コマンド
settings-app-name = アプリ名
settings-example = 例: { $example }
settings-ai-commit-message = AI によるコミット メッセージ
settings-ai-providers = AI プロバイダー
settings-ai-providers-detail = ドラッグで並べ替えます。最初に応答したプロバイダーが使われます。
settings-available = 利用可能
settings-not-available = 利用不可
settings-version-control = バージョン管理
settings-jj-tool-config = jj ツール設定
settings-jj-tool-config-detail = diff、edit、merge
settings-copy-jj-tool-config = jj ツール設定をコピー
settings-copy-config = 設定をコピー
settings-cli-unavailable = 利用不可: ホーム ディレクトリがありません
settings-cli-link-missing = リンク先が見つかりません: { $target }
settings-cli-links-to = この項目は { $target } へのリンクです
settings-cli-unknown-file = JayJay がインストールしていないファイルがすでにあります
settings-cli-unmanaged = { $reason }。JayJay でこのコマンドを管理する場合は、手動で削除してください。
settings-forges = Git ホスティング
settings-not-signed-in = サインインしていません
settings-sign-in-title = { $host } にサインイン
settings-sign-in-detail = JayJay がアカウントを使えるように、ブラウザーでこのコードを入力してください。
settings-sign-in-code = { $url } で { $code } を入力
settings-requesting-code = サインイン コードを要求中…
settings-waiting-for-approval = 承認を待っています…
settings-copy-code-and-open = コードをコピーしてブラウザーを開く

settings-identity = ID
settings-identity-not-set-up = 未設定
settings-identity-title = ID を設定
settings-identity-detail = jj は、あなたが作成するチェンジにこの名前とメール アドレスを記録します。
settings-identity-name = 名前
settings-identity-name-placeholder = あなたの名前
settings-identity-email = メール
settings-loading-config = jj の設定を読み込み中…
settings-config-not-loaded = jj の設定が読み込まれていません。
settings-config-not-found = 設定が見つかりません

settings-tagline = Jujutsu のためのネイティブ GUI
settings-version = バージョン { $version }
settings-version-build = バージョン { $version } • ビルド { $build }
settings-love-jayjay = JayJay を気に入りましたか？
settings-sponsor = スポンサー
settings-star-on-github = GitHub でスター
settings-check-updates = アップデートを自動的に確認
settings-update-channel = アップデート チャンネル
settings-update-stable = 安定版
settings-update-beta = ベータ版

settings-privacy = プライバシー
settings-diagnostics = 診断
settings-debug-mode = デバッグ モード
settings-debug-mode-detail = より詳しいログを記録します。「フィードバックを送信」はメールにログを添付するか、ほかのメール アプリで添付できるようにログを表示します。
settings-review-data = レビュー データ
settings-review-data-detail = レビューのマークとメモはこの Mac に保存されます。消去するとすべてのリポジトリに影響し、元に戻せません。
settings-review-marks-and-notes = レビューのマークとメモ
settings-review-summary = マーク { $marks } 件、メモ { $notes } 件
settings-clear-review-title = すべてのレビューのマークとメモを消去しますか？
settings-clear-review-message = すべてのリポジトリから{ $summary }を削除します。この操作は元に戻せません。
settings-prune-review = 整理…
settings-prune-review-title = レビュー データを整理しますか？
settings-prune-review-confirm = 整理
settings-prune-review-message = 最近使ったリポジトリの変更可能な変更に属さない{ $summary }を削除します。最近使ったリポジトリ以外のレビュー データもすべて削除されます。この操作は元に戻せません。
settings-prune-review-nothing-title = 整理するものはありません
settings-prune-review-nothing = すべてのレビューのマークとメモは、最近使ったリポジトリの変更可能な変更に属しています。
settings-prune-review-failed-title = レビュー データを整理できませんでした
settings-custom = カスタム
settings-file-explorer = エクスプローラー
settings-cli-install-is-not-supported-on = このプラットフォームでは CLI のインストールにまだ対応していません
settings-cli-already-installed = CLI はインストール済みです
settings-cli-installed = CLI をインストールしました
settings-cli-install-failed = CLI をインストールできませんでした
settings-cli-binary-not-found-in-app = アプリ バンドル内に CLI バイナリが見つかりません
settings-cli-not-installed-by-jayjay = { $path } は JayJay がインストールしたものではありません。手動で削除してください
settings-appimage-not-found = { $path } に AppImage が見つかりません
settings-cli-not-on-path-fish = { $dir } が PATH に含まれていません。~/.config/fish/config.fish に追加してください: fish_add_path { $dir }
settings-cli-not-on-path = { $dir } が PATH に含まれていません。{ $file } に追加してください: export PATH="{ $dir }:$PATH"
settings-cli-not-executable = CLI バイナリを実行できません: { $path }
settings-cli-add-to-rc-fish =
    { $file } に追加してください:
    fish_add_path { $dir }
settings-cli-add-to-rc =
    { $file } に追加してください:
    export PATH="{ $dir }:$PATH"
settings-terminal-app-name = アプリ名
settings-terminal-command = コマンド
settings-terminal-command-powershell = コマンド（PowerShell の引数を指定可能）
settings-cli-nothing-installed-at = { $path } には何もインストールされていません
settings-cli-already-linked-at = jayjay はすでに { $path } にリンクされています。
settings-cli-linked-at = jayjay は { $path } にリンクされました。
settings-cli-linked-not-in-path =
    jayjay は { $path } にリンクされていますが、そのディレクトリは PATH に含まれていません。
    
    { $hint }
settings-cli-was-linked-not-in-path =
    jayjay は { $path } にリンクされましたが、そのディレクトリは PATH に含まれていません。
    
    { $hint }

settings-page-flock = Flock
settings-flock-title = JayJay Flock
settings-flock-dock-icon = Dock アイコン
settings-flock-dock-icon-detail = 選んだ鳥は「情報」にも表示されます。
settings-flock-claim = スポンサーへのささやかな贈り物
settings-flock-unlock = GitHub でロック解除…
settings-flock-verify = スポンサーシップを確認
settings-flock-verify-detail = 記念の羽根と、Dock に並ぶ新しい鳥たちが手に入ります。
settings-flock-checking = GitHub のサインインを確認中…
settings-flock-another-account = 別の GitHub アカウントを使用…
settings-flock-not-sponsored = { $login } への個人スポンサーシップが見つかりませんでした。別のアカウントを試すか、スポンサーになって贈り物を受け取ってください。
settings-flock-thanks = あなたのおかげで、この鳥は飛び立てました。
settings-flock-feather-title = Flock の羽根
settings-flock-keep = この羽根はずっとあなたのものです。
settings-flock-replay = 羽根のアニメーションをもう一度再生
settings-flock-your-feather = あなたの羽根
settings-flock-privacy-detail = まず既存の GitHub ログインを試します。それでスポンサーシップを確認できない場合は、サインインで読み取り専用のプロフィール アクセスを求めます。
settings-flock-sponsor = スポンサーになる
settings-flock-icon-classic = クラシック
settings-flock-icon-fish-owl = シマフクロウ
settings-flock-icon-golden-pheasant = キンケイ
settings-flock-icon-kingfisher = カワセミ
settings-flock-icon-flycatcher = ヒタキ
settings-flock-sign-in-failed = GitHub でこのサインインを確認できませんでした。もう一度お試しください。
settings-flock-forget = このアカウントを忘れる
settings-flock-code-enter = スポンサー コードを入力…
settings-flock-code-title = スポンサー コードを入力
settings-flock-code-detail = GitHub Sponsors のウェルカム メールに記載されています。サインインは不要です。
settings-flock-code-field = スポンサー コード
settings-flock-code-name = 羽根に刻む名前
settings-flock-code-unlock = ロック解除
settings-flock-code-invalid = コードが一致しません。確認してもう一度お試しください。
settings-flock-about-icon = 「情報」のアイコン
settings-flock-about-detail = 「情報」に表示する鳥を選びます。
settings-flock-gift-detail = 記念の羽根と、「情報」に登場する新しい鳥たちが手に入ります。
settings-repository-windows = リポジトリのウインドウ
settings-workspace-tabs = 同じリポジトリのワークスペースをタブで開く
settings-workspace-tabs-detail = オフにすると、ワークスペースごとにウインドウを開きます。リポジトリが異なる場合は、常に別のウインドウで開きます。
