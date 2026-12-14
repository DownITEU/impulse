## Shared

off = Off
on = On
decrease = Diminuir
increase = Aumentar
reveal = Mostrar senha
previous = Anterior
next = Próximo
close = Fechar
# clear-filter = Clear filter
cancel = Cancelar
# done = Done
# day ={ $day } { $month ->
#     [1] Jan
#     [2] Feb
#     [3] Mar
#     [4] Apr
#     [5] May
#     [6] Jun
#     [7] Jul
#     [8] Aug
#     [9] Sep
#     [10] Oct
#     [11] Nov
#    *[12] Dec
# } { $year }
# A number's marks: between thousands, before decimals.
number-group = .
number-decimal = ,

## Tray: Windows menu words

tray-open = Abrir Impulse
tray-stop = Parar o trainer
tray-overlay = Overlay
tray-quit = Sair

## Failures: a kind's words fit after "It could not be loaded:"

failure-offline = sem conexão
failure-no-browser = o Microsoft Edge WebView2 Runtime não está instalado
failure-signed-out = sem login
failure-full = sem espaço livre
failure-not-found = não encontrado
failure-unsupported = ainda sem suporte
# outdated, English now: a setting is missing: see Settings, Sources
failure-setup-needed = falta configurar o app (Configurações > App)
failure-game-not-found = jogo não encontrado
failure-launch-failed = o launcher não conseguiu iniciar o jogo: o log tem os detalhes
failure-not-started = o jogo não iniciou a tempo: verifique o launcher dele e tente de novo
failure-not-running = o jogo não foi iniciado a tempo: inicie o jogo e tente de novo
# outdated, English now: this trainer works only with a game you start yourself: start it, then press Attach
failure-external-launch = este trainer só funciona com um jogo que você inicia: inicie o jogo e depois pressione Jogar + trainer
failure-game-exited = o jogo fechou antes de o trainer entrar
failure-refused = recusado
failure-elevated = o jogo está rodando como administrador: reinicie o Impulse como administrador
failure-protected = a proteção do jogo bloqueia trainers
failure-needs-64 = o trainer precisa da versão de 64 bits do jogo: inicie essa
failure-needs-32 = o trainer precisa da versão de 32 bits do jogo: inicie essa
failure-load-failed = não foi possível carregar o trainer no jogo: o log tem os detalhes
failure-trainer-failed = o trainer não iniciou no jogo: o log tem os detalhes
failure-restart = o jogo já está em execução: feche-o e depois inicie-o por aqui
failure-internal = algo deu errado: o log tem os detalhes
# outdated, English now: { $why }: see Settings, Sources
failure-place = { $why } (Configurações > App)

## Page

catalog-failed-tag = [ Sem catálogo ]
catalog-failed = Catálogo de jogos indisponível
catalog-failed-body = Não deu para baixar o catálogo: { $why }. O Impulse tenta de novo na próxima vez que iniciar.
trouble-network-blocked-title = O acesso do Impulse à internet está bloqueado
trouble-network-blocked = Um firewall ou antivírus está bloqueando o acesso (erro 10013 do Windows). Libere o Impulse.exe lá e reinicie o Impulse.
library-filter = filtrar
picker-filter = nome do jogo
# picker-find-filter = game, setting or action
# page-search-everything = search everything
page-search-key = Ctrl K
page-add-game = Adicionar jogo
page-get-on = Obter em { $store }
page-add-manually = Adicionar jogo manualmente...
page-signed-out = Sem login
page-admin = Executando como administrador: jogos abertos como administrador também conectam
page-overlay = Overlay
# page-overlay-mode = Overlay mode
# page-hotkeys = Hotkeys
# page-inherited = { $value } · Default
page-star = Adicionar aos favoritos
page-unstar = Remover dos favoritos
page-folder = Abrir a pasta do jogo
page-launcher = Abrir em { $launcher }
page-source = Opções do jogo
# page-menu-game = Game
# page-engines = Engines
# page-tab-none = None
# page-tab-mods = { $count } mods
# page-tabs-locked = The engine can't change during a run
# page-tables = Tables
# page-tables-yours = Your tables
# page-table-import = Import table…
# page-table-all = All tables
# page-table-settings = Settings
# page-table-remove = Remove from this game
# page-table-none = No table yet
# page-table-yours = Your file
# page-table-removed = { $name } removed from this game
# page-undo = Undo
# page-table-mods = { $count } mods
# page-table-wait = { $count } wait
# outdated, English now: As in settings
page-as-settings = Como nas configurações
page-custom = Manual
page-live = Ativo
page-active = { $active ->
    [0] { $active }/{ $total } ativos
    [one] { $active }/{ $total } ativo
   *[other] { $active }/{ $total } ativos
}
page-idle = Off
page-log = Log
page-hotkeys-on = Atalhos on
page-hotkeys-off = Atalhos off
disclaimer-title = Antes de começar
disclaimer-lead = O Impulse é um app não oficial para sua conta { $sources }, não criado nem endossado por { $sources }.
disclaimer-does = O que o Impulse faz
disclaimer-does-sign-in = Faz login na sua conta.
disclaimer-does-ask = Busca seus jogos, trainers e mapas em { $sources }.
disclaimer-does-download = Baixa componentes ausentes só quando você clicar em Baixar.
disclaimer-does-local = Mantém seu login e suas configurações neste PC.
disclaimer-not = O que o Impulse não faz
disclaimer-not-password = Não salva sua senha nem a envia para outro lugar além de { $sources }.
disclaimer-not-change = Não altera sua conta nem o app { $sources }.
disclaimer-not-analytics = Não coleta estatísticas de uso nem envia nada sobre você aos desenvolvedores.
# disclaimer-ban-risk = Trainers and tables can get you banned in online games. Tables are for single-player. Use them at your own risk.
# disclaimer-everyone = Everyone
# disclaimer-account = Your { $sources } account
# disclaimer-turn-off = Turn off
# disclaimer-understand = I understand
# first-step-engines = Engines
# first-step-agree = Agree
# first-step-setup = Set up
# engines-title = What should Impulse run?
# engines-body = Pick one or both. Settings, Sources changes it later; nothing of an engine you leave off is downloaded or shown.
# engines-needs = Needs
# engines-both = Both: a game switches between them
# first-setup-title = Set up
# first-continue = Continue
# first-back = Back
# first-finish = Finish
# first-finish-without = Finish without it
# first-folder-pick = Choose its folder...
# first-folder-change = Choose another folder...
# first-sign-in = Sign in to { $sources }
# first-signed-in = Signed in as { $name }
disclaimer-accept = Concordo
disclaimer-exit = Sair
signed-out-title = Falha no login
signed-out-body = O Impulse não conseguiu fazer login em { $sources }. Confira se o app está instalado, se a conta está conectada neste PC e se há conexão com a internet. Depois, tente de novo. Sem login, os trainers não carregam.
signed-out-no-browser = O Impulse acessa { $sources } pelo Microsoft Edge WebView2 Runtime, que não está instalado neste PC. Instale-o e tente de novo. Os trainers não carregam enquanto isso não funcionar.
signed-out-get-browser = Obter WebView2
signed-out-retry = Tentar de novo
signed-out-why = Motivo: { $why }
signed-out-trying = Entrando…
signed-out-close = Fechar
signed-out-form-title = Entrar
signed-out-unofficial = Login não oficial
signed-out-form-body = O Impulse não é feito por { $sources }. Sua senha vai só para { $sources } e não fica salva.
signed-out-login = E-mail ou nome de usuário
signed-out-password = Senha
signed-out-sign-in = Entrar
signed-out-confirm = Confirme que você é humano na janela menor
signed-out-no-account = Não tem uma conta?
signed-out-sign-up = Criar uma
signed-out-reset = Esqueceu a senha?
setup-title = Componentes
setup-title-missing = Faltando
setup-body = O Impulse precisa deles para fazer login e rodar os trainers.
setup-missing = Não está neste PC
setup-download = Baixar
setup-update = Atualizar para { $version }
setup-cancel = Cancelar
setup-retry = Tentar de novo
setup-why = Motivo: { $why }
setup-installing = Instalando…
setup-progress = { $done } de { $total } MB
setup-progress-open = { $done } MB
setup-check = Verificar atualizações
setup-checking = Verificando…
setup-current = Tudo está atualizado
page-minimize = Minimizar
page-maximize = Maximizar
page-restore = Restaurar

## Library

library-favorites = Favoritos
library-games = Jogos
library-no-match = Sem resultados
# library-filtered = { $shown } of { $total }
# library-no-trainers = Hidden by the trainer filter
# library-show-all = Include all games
library-add = Jogo
library-add-game = Adicionar um jogo
library-resize = Redimensionar a lista de jogos
library-live = Ativo
# library-waiting = Waiting
# library-update = Update
# library-no-trainer = No trainer
# library-engine-count = { $engine } { $count }
# library-menu = List options
# library-actions = Game actions
# library-start-alone = Start without mods
# library-sort = Sort
# library-sort-played = Last played
# library-played-on = Last played { $date }
# library-sort-most = Most played
# library-sort-name = Name A-Z
# library-sort-name-back = Name Z-A
# library-trainer-only = Only games with a trainer
library-scanning-tag = [ Buscando ]
library-scanning = Buscando jogos instalados
library-scanning-body = Conferindo o catálogo e as instalações dos launchers.
library-empty-tag = [ Sem jogos ]
library-empty = Nenhum jogo instalado detectado
library-empty-body = O Impulse procura jogos que tenham trainer nas instalações da Steam, Epic, GOG, Ubisoft, Xbox, Rockstar e EA.
library-source-exe = EXE  { $file }
# outdated, English now: Add .exe
library-source-add = + .exe
library-source-change = Trocar .exe
library-source-remove = Remover .exe
library-source-trainer = Trocar trainer...
library-source-own-trainer = Trainer próprio
# library-source-import = Import { $name }...
# library-import-pick = Choose file
# library-imported = { $name } is this game's trainer now
# library-held = A running game uses it
# import-title = Importing { $name }
# import-replace-title = Replace { $name }?
# import-done = { $name } imported
# import-unlinked = { $name } imported, not set as this game's trainer
# import-failed = Not imported
# import-replace-failed = The new file was not used
# import-copied = { $done } of { $total }
# import-holds = What it holds
# import-wait-hint = settable once their script is on
# import-hotkeys = { $count ->
#     [one] 1 hotkey from the file
#    *[other] { $count } hotkeys from the file
# }
# import-hotkeys-hint = rebind them like any trainer's
# import-single = Single-player only: it writes into the game's memory.
# import-checked = { $file } was checked.
# import-mods = Mods
# import-added = { $count } added
# import-removed = { $count } removed
# import-kept = { $count } kept
# import-yours = Yours
# import-yours-kept = Hotkeys, pins and collections of kept mods stay
# import-serves = { $count ->
#     [one] It serves 1 game
#    *[other] It serves { $count } games
# }
# import-replace = Replace
# import-replaced = { $name } replaced
# import-stays = { $name } stays as it was.
# import-another = Choose another file
# import-more = { $names } and { $count } more
# sources-tables-empty = No tables yet
# sources-tables-empty-hint = Import one from a game's Cheat Engine tab, or drop a .CT file on the window.
# sources-table-serves = serves { $games }
# sources-table-serves-none = serves no game now
# sources-table-replace = Replace with a newer file
# sources-table-show = Show the file
# sources-table-delete = Delete
# sources-table-delete-title = Delete { $name }?
# sources-table-delete-serves = { $count ->
#     [one] It serves { $games }.
#    *[other] It serves { $count } games: { $games }.
# }
# sources-table-delete-serves-none = It serves no game now.
# sources-table-delete-goes = Its pins, hotkeys and collections go with it. The file on your disk stays.
# sources-table-not-deleted = Not deleted: { $why }
# sources-table-code-trusted = Code trusted
# sources-table-code-off = Code off
# sources-table-code-trust = Trust its code
# sources-table-code-keep-off = Keep its code off
# sources-table-code-failed = Not changed: { $why }
# code-title = This table runs its own code
# code-cheats = Records that run it
# code-more = and { $count } more
# code-hint = Asked once per table. Kept off, they stay listed as not supported. Change it in Settings, Sources.
# code-keep-off = Keep them off
# code-trust = Trust this table
library-source-version = Versão
# library-version-current-latest = Latest
# library-version-newest = { $date } (latest)
# library-version-undated = Undated
library-version-loading = Carregando...
library-version-none = Nenhuma versão listada

## Picker

picker-title = Adicionar jogo
picker-owned = Encontramos mais de um jogo. Qual deles é o certo?
picker-unowned = Sem resultados no catálogo. Busque pelo nome.
picker-in-library = { $store }  Na biblioteca
picker-prompt = Selecione o .exe do jogo
picker-trainer-title = Escolher um trainer
picker-trainer = Primeiro as outras lojas, depois por nome: um trainer de outra versão pode não servir
picker-in-use = Em uso
# outdated, English now: Search
picker-find-title = Buscar um jogo
# outdated, English now: Games, settings and actions · ↑ ↓ to choose, Enter to open
picker-find = Todos os trainers por nome · ↑ ↓ para escolher, Enter para abrir
# picker-switch = Switch to { $engine }
# picker-recent = Recent
# picker-none = Nothing found
# add-program = Program
# add-trainer = Trainer
# add-change = Change
# add-yes = Add
# add-named-catalog = Named { $name }, from the catalog
# add-named-folder = Named { $name }, from its folder
# add-match-name = { $engine }: { $name }
# add-match = the catalog's match
# add-no-trainer = no trainer yet
# add-in-library = in your library
# add-find = Find it in the catalog...
# add-find-hint = nothing matched: choose it by name
# add-import-hint = a { $files } file you downloaded
# add-none = None for now
# add-none-hint = add one later on its page

## Drop

# drop-import = Drop to import
# drop-import-for = { $kind } for { $game }
# drop-open = Open a game first
# drop-busy = Stop the trainer first
# drop-open-for = Then drop the { $kind } here
# drop-add = Drop to add a game
# drop-refused = Drop one file: { $types }

## Cheats

cheats-failed-tag = [ Sem dados ]
cheats-failed = Lista de mods não baixada
cheats-failed-body = Não foi possível baixar: { $why }. O Impulse tenta de novo ao abrir o jogo.
cheats-filter = digite para buscar mods
cheats-filter-key = Ctrl F
cheats-pinned = Fixados
cheats-kept = Depois do primeiro download, a lista fica salva neste PC.
cheats-notes = Leia antes de jogar
cheats-no-trainer-tag = [ Sem trainer ]
cheats-no-trainer = Ainda sem trainer para { $game }
cheats-no-trainer-body = Este jogo ainda não tem trainer. Quando sair um, o Impulse avisa na biblioteca.
cheats-other-store = Ainda não há um para esta loja, mas a versão de { $store } tem. As versões podem variar entre lojas, então pode não servir na sua.
cheats-use-trainer = Usar o trainer de { $store }
cheats-other-trainer = Outro trainer...
cheats-not-installed = Não instalado · adicione o jogo para usar os mods
cheats-loading-tag = [ Carregando ]
cheats-loading = Carregando a lista de mods
# Optional selector: $count
cheats-shown = { $count ->
    [0] { $shown } mods
    [one] { $shown } mod
   *[other] { $shown } mods
}
# cheats-filtered = { $shown } of { $total } mods
# cheats-hidden = List options · { $count } hidden
# cheats-clashes = { $count ->
#     [one] List options · 1 hotkey clashes
#    *[other] List options · { $count } hotkeys clash
# }
# cheats-all-hidden = All categories are hidden
# cheats-no-visible-match = No matches in visible categories
cheats-no-match = Nenhum mod encontrado
cheats-updated = Jogo atualizado
cheats-updated-body = O trainer ainda não é compatível com esta versão do jogo. Alguns mods podem não funcionar até sair uma atualização do trainer.
# cheats-refused = { $count ->
#     [one] 1 mod did not apply: the trainer may not fit this game version
#    *[other] { $count } mods did not apply: the trainer may not fit this game version
# }
# cheats-refused-body = They are marked below for this session.
# cheats-refused-show = Show them
# cheats-refused-all = Show all
cheats-set = Usar
cheats-set-done = OK
# cheats-send = Send
# cheats-sent = Sent
# cheats-game = Game
# cheats-value = value
# cheats-not-applied = Not applied
cheats-execute = Ativar
cheats-execute-done = Feito
cheats-save = Salvar
# Optional selector: $count
cheats-saved = { $count ->
    [one] { $saved } salvo
   *[other] { $saved } salvos
}
cheats-save-tip = Os mods ativos no fim da sessão são reativados na próxima.
cheats-reset = Resetar
# cheats-reset-all = Reset all
# cheats-clear-saved = Clear saved
# cheats-menu = List options
# cheats-menu-categories = Categories
# cheats-menu-keyboard = Keyboard
# cheats-menu-numpad = Move numpad keys to Alt + digits
# cheats-numpad-moved = { $count ->
#     [one] Moved { $count } key off the numpad
#    *[other] Moved { $count } keys off the numpad
# }
# cheats-menu-reset-hotkeys = Reset hotkeys
# cheats-menu-reset-filters = Show all categories
# cheats-reset-hotkeys-ask = Every key you bound for { $name } goes back to the trainer's own.
# cheats-menu-unset-hotkeys = Unset all hotkeys
# cheats-unset-hotkeys-ask = No key of { $name } stays bound, the trainer's own neither.
# cheats-collections-empty = No collections: turn mods on, then press +
cheats-collect-tip = Salva os mods ativos em uma coleção.
cheats-edit = Editar
cheats-delete = Excluir
cheats-name-field = nome
cheats-cancel = Cancelar
cheats-name = Nome
cheats-icon = Ícone
# Optional selector: $count
cheats-collection-mods = { $count ->
    [0] { $mods } mods
    [one] { $mods } mod
   *[other] { $mods } mods
}
cheats-edit-collection = Editar coleção
cheats-new-collection = Nova coleção
cheats-pin = Fixar
cheats-unpin = Desafixar
# cheats-waits = Turn on { $name } first
# cheats-unsupported = Not supported
# cheats-on = { $count } on
# cheats-unsupported-fold = { $count } not supported: { $kinds }
# cheats-unsupported-count = { $count } not supported
# cheats-table-title = No table for { $game }
# cheats-table-drop = or drop a file on the window
# cheats-table-imported = imported { $day }
# cheats-table-work = { $count } work
# cheats-table-wait = { $count } wait for a script

## Hotkeys

hotkeys-press-keys = Tecle
hotkeys-off = Off
hotkeys-in-game = No jogo
hotkeys-global = Global
hotkeys-enabled = Atalhos
hotkeys-enabled-hint = ativa os atalhos do trainer durante a sessão
hotkeys-works-in = Onde usar
hotkeys-works-in-hint = no jogo: só quando o jogo está em primeiro plano
# outdated, English now: Esc cancel · Bksp default · Del unset
hotkeys-bind-hint = Esc cancela · Bksp padrão · Del remove
# hotkeys-bind-hint-required = Esc cancel · Bksp default
# hotkeys-clash-tip = Also fires: { $names } · Right-click to fix
# hotkeys-menu = Hotkey
# hotkeys-change = Change keys
# hotkeys-unset = Unset
# hotkeys-default = Default: { $keys }
# hotkeys-none = none
# hotkeys-unset-other = Unset { $name }
# hotkeys-block = Don't pass to the game
# hotkeys-blocked-tip = The game does not get this press
# hotkeys-hold = Only while held
# hotkeys-held-tip = On only while held
# hotkeys-blocked-held-tip = On only while held · The game does not get this press
# hotkeys-app = App hotkeys
# hotkeys-app-hint = the overlay's and the map's keys
# hotkeys-group-pins = Map pins
# hotkeys-pin-here-hint = drops a pin where you stand
# hotkeys-pin-shot-hint = drops a pin where you stand, with a screenshot
# hotkeys-reset-app = Reset app hotkeys
# hotkeys-reset-app-ask = Every app hotkey goes back to its default.
# hotkeys-unset-app = Unset app hotkeys
# hotkeys-unset-app-ask = No app hotkey stays bound but the overlay's own.

## Trainer

trainer-none = Sem trainer
# outdated, English now: { $count ->
#     [one] { $count } mod
#    *[other] { $count } mods
# }
trainer-mods = { $count ->
    [0] { $count } mods
    [one] { $count } mod
   *[other] { $count } mods
}
trainer-from = Trainer de { $store }
trainer-version = v{ $version }
trainer-version-unknown = Versão desconhecida
trainer-not-installed = Não instalado
trainer-update-pending = Aguardando update
trainer-sessions = { $count ->
    [one] { $count } sessão
   *[other] { $count } sessões
}
trainer-played-min = { $count } min de jogo
# Optional selector: $count
trainer-played-hours = { $hours } h de jogo

## Run

run-no-cheats = a lista de mods ainda não carregou
# run-switching = an engine is turning on or off, try again in a moment
run-preparing = Preparando o trainer
run-launching = Iniciando o jogo
run-waiting = Aguardando o jogo
run-attaching = Carregando o trainer
run-stopping = Parando o trainer
run-stop = Parar
run-launch = Jogar + trainer
# run-attach = Attach
# run-start-game = Start game
# run-start-first = Start the game, then Attach
# run-running = { $exe } is running
run-enter = Enter
run-session = Sessão
run-last-session = Última sessão
run-active = Ativos
run-hotkeys = Atalhos
run-idle = Trainer parado · inicie o jogo para usar os mods
run-unconfirmed-title = Jogo atualizado
run-unconfirmed-body = O trainer ainda não é compatível com esta versão do jogo. Alguns mods podem não funcionar até sair uma atualização do trainer. Jogar mesmo assim?
run-unconfirmed-skip = Sempre jogar
run-ask-cancel = Cancelar
run-unconfirmed-play = Jogar mesmo assim
run-unconfirmed-ask = Avisar quando o jogo atualizar
run-unconfirmed-ask-hint = perguntar antes de jogar quando a versão do jogo for mais nova que a suportada pelo trainer
run-elevate-title = O jogo roda como administrador
run-elevate-body = O Impulse também precisa rodar como administrador para se conectar a ele, incluindo os atalhos e o overlay.
run-elevate-restart = Reiniciar como administrador
run-rival-wait = Aguardando { $app } fechar
run-rival-close = Fechar { $app }
run-rival-elevated = { $app } está rodando como administrador: feche-o você mesmo e inicie de novo
# run-unstopped = Mods may stay on until the game restarts
# run-ended = The run stopped: { $why }

## Map

teleport-failed = Falha no teleporte: { $why }
map-failed-tag = [ Sem mapa ]
map-failed = Mapa indisponível
map-failed-body = Não foi possível carregar: { $why }.
map-title = Mapa
map-none = Sem mapa interativo para este jogo
map-link = Vincular mapa
map-unlink = Desvincular mapa
map-link-title = Vincular mapa
map-link-caption = Qual destes mapas é do seu jogo?
map-link-empty = Nenhum mapa encontrado com esse nome.
map-refresh = Atualizar
map-tour = Tour do mapa
map-data = Dados
map-import-from = Importar de { $source }
map-loading-tag = [ Carregando ]
map-loading = Carregando o mapa
map-loading-body = Os marcadores e as imagens do mapa ficam salvos neste PC depois do primeiro carregamento.
map-search = buscar local, grupo ou palavra
map-search-in = buscar aqui
map-search-key = Ctrl F
map-search-clear = Limpar busca
map-unfinished = O mapa ainda está em construção. Alguns marcadores podem mudar de lugar ou ainda não aparecer.
map-view = Ver
map-view-everything = Tudo
map-view-nothing = Nada
map-view-custom = Personalizado
map-view-count = { $view } ({ $count })
map-my-views = Minhas visualizações
map-view-save-current = Salvar atual como visualização…
map-view-rename = Renomear
map-view-delete = Excluir
map-view-changed = Você alterou esta visualização
map-view-reset = Redefinir
map-view-update = Atualizar
map-view-save-new = Salvar como nova…
map-view-show-only = Mostrar só este
map-view-show-all = Mostrar tudo
map-view-save = Salvar visualização
map-view-rename-title = Renomear visualização
map-view-name = Nome
map-view-cancel = Cancelar
map-view-keeps = O que ela guarda
map-view-groups = Grupos no mapa
map-view-found = Filtro de achados
map-view-all = Todos
map-view-none = Nenhum
map-view-some = { $names } ({ $shown } de { $all })
map-view-kept = Salva por mapa, neste PC.
map-found = Achado
map-found-count = Achados
map-found-in = Achados · { $group }
map-found-percent = · { $percent }%
map-mark-found = Marcar como achado
map-mark-all-found = Marcar todos como achados
map-clear-found = Limpar achados
map-unfound = Pendentes
map-back = Voltar a todos os grupos
map-on-map = No mapa
map-teleport = Teleportar
map-teleportable-only = Só teleportáveis
map-teleport-here = Teleportar aqui
map-teleport-height = Altura do teleporte
map-teleport-height-hint = Somada à altura do teleporte até os marcadores e pontos do mapa, em unidades do jogo
map-pin-here = Marcar aqui
map-pin-shot = Marcar aqui com foto
map-confirm-teleport = Confirmar teleporte
map-delete-pin = Excluir marcador
map-delete-pin-hint = Remove de Meus marcadores
map-confirm-delete = Confirmar exclusão
map-confirm-delete-hint = Pressione de novo para excluir de vez
map-add-pin = Adicionar meu marcador aqui
map-my-pin = Meu marcador
map-my-pins = Meus marcadores
# Optional selector: $count
map-pin-name = Meu marcador { $number }
map-name-field = nome deste marcador
map-note-field = anotação
map-no-pins = Clique com o botão direito no mapa para adicionar um.
map-group = Grupo
map-group-none = Sem grupo
map-group-pick = Escolher um grupo
map-group-search = Buscar um grupo
map-built-in = Integrados
map-my-map = Meu mapa
map-mine = Meu
map-group-new-in = Novo grupo em { $category }…
map-category-new = Nova categoria…
map-group-new = Novo grupo
map-group-name = Nome
map-group-category = Categoria
map-category-name = Nome da nova categoria
map-group-color = Cor
map-group-color-follows = Da categoria
map-group-cancel = Cancelar
map-group-save = Salvar grupo
map-icon = Ícone
map-icon-pick = Escolher um ícone
map-icon-search = Buscar um ícone
map-icon-default = Padrão
map-icon-upload = Enviar…
map-my-icons = Meus ícones
map-my-icon = Meu ícone
map-regions = Regiões
map-layer-regions = Regiões
# Optional selector: $count
map-places = { $count ->
    [0] { $places } locais
    [one] { $places } local
   *[other] { $places } locais
}
map-no-matches = Nada encontrado. Tente o nome de um grupo ou um termo mais curto.
map-show-more = Mostrar mais { $count }
map-nearby = Próximos
map-copy = Copiar
map-copied = Copiado
map-hide-group = Ocultar o grupo { $group } no mapa
map-hide-group-hint = Traga de volta com No mapa na lista do grupo
map-this-pin = Este marcador
map-pin-hide = Ocultar este marcador
map-pin-hide-hint = Sai do mapa e das contagens
map-pin-unhide = Mostrar este marcador
map-pin-unhide-hint = Volta ao mapa e às contagens
map-pin-copy = Criar minha cópia
map-pin-copy-hint = Oculta o original e coloca sua cópia no grupo
map-add-media = Adicionar mídia
map-media-remove = Remover
map-hidden-pins = Marcadores ocultos
map-pin-drag = Alt + arrastar move
map-video = Vídeo
map-photo = Foto
map-layer-labels = Nomes no mapa
map-layer-clusters = Agrupar marcadores
map-layer-mini-clusters = Também no minimapa
map-layer-rises = Alturas próximas
map-axis-x = X
map-axis-y = Y
map-axis-z = Z
map-open = Abrir mapa
map-sidebar = Mostrar/ocultar barra lateral
map-media = Mídia
map-follow = Seguir jogador
map-zoom-in = Aproximar
map-zoom-out = Afastar
map-layers = Camadas
map-style = Estilo do mapa
map-show-on-map = Mostrar no mapa
map-player = Jogador
map-player-accent = Destaque do tema
map-player-size = Tamanho
map-player-small = Pequeno
map-player-medium = Médio
map-player-large = Grande
map-player-shape = Formato
map-player-crosshair = Mira
map-player-arrow = Seta
map-player-dot = Ponto
map-player-cone = Cone de direção
map-player-cone-off = Off
map-player-cone-short = Curto
map-player-cone-long = Longo
map-more = Mais
map-keys-game = Com o jogo em primeiro plano
map-pin-off = Inicie o jogo para marcar onde você está
map-follow-off = Inicie o jogo para seguir
map-teleport-off = Inicie o jogo para teleportar
map-this-spot = Este ponto
map-pin-name-new = Meu marcador { $number }
map-teleported = Teleportado
map-pin-deleted = Marcador excluído
map-imported = Importado
map-import-counts = Achados: { $found } · novos marcadores: { $added } · atualizados: { $updated }
map-import-failed = Não importado: { $why }
map-pack-export = Exportar pacote…
map-pack-import = Importar pacote…
map-pack-export-title = Exportar pacote
map-pack-import-title = Importar pacote
map-pack-name = Nome
map-pack-author = Autor
map-pack-description = Descrição
map-pack-holds = O que contém
map-pack-counts = Marcadores: { $pins } · grupos: { $groups } · categorias: { $categories } · ocultos: { $hidden }
map-pack-size = Tamanho aproximado: { $size }
map-pack-with-progress = Com meu progresso
map-pack-with-views = Com minhas visualizações ({ $count })
map-pack-views = Visualizações: { $count }
map-pack-take-progress = Com o progresso do pacote (achados só somam)
map-pack-save = Exportar…
map-pack-take = Importar
map-pack-restore = Restaurar
map-pack-cancel = Cancelar
map-pack-pick = Escolher um pacote
map-pack-file = Pacote de mapa
map-pack-saved = Pacote exportado
map-pack-not-saved = Não exportado: { $why }
map-pack-taken = Pacote importado
map-pack-restored = Meu mapa restaurado
map-pack-unreadable = Não é um pacote ou está corrompido
map-pack-by = Por { $author } · revisão { $revision }
map-pack-revision = Revisão { $revision }
map-pack-elsewhere = Este pacote é de { $map }: abra esse mapa para importá-lo.
map-pack-own = Seu próprio mapa: Meu mapa volta para esta versão.
map-pack-newer = Atualiza o que você já tem (revisão { $revision }).
map-pack-older = Mais antigo que o que você já tem (revisão { $revision }).
map-pack-same = Você já tem esta revisão.
map-pack-remove = Remover pacote
map-pack-remove-again = Pressione de novo para remover
map-pack-not-removed = Não removido: { $why }
map-pack-pin-copy-hint = Fica livre para editar; este continua no pacote
map-pin-show-anyway = Mostrar mesmo assim
map-pin-show-anyway-hint = Volta ao mapa, mesmo com um pacote ocultando
map-pin-hidden-by = Ocultado por { $who }
map-hidden-by-you = você
map-actions = Ações
map-group-new-here = Novo grupo aqui…
map-show-all = Mostrar todos
map-hide-all = Ocultar todos
map-group-show = Mostrar no mapa
map-group-hide = Ocultar no mapa
map-mark-unfound = Marcar como não achado
map-group-edit = Editar grupo…
map-group-edit-title = Editar grupo
map-group-delete = Excluir grupo…
map-group-delete-title = Excluir grupo
map-group-delete-ask = Excluir { $name }? Os marcadores continuam em Meus marcadores.
map-category-edit = Editar categoria…
map-category-new-title = Nova categoria
map-category-edit-title = Editar categoria
map-category-save = Salvar categoria
map-category-delete = Excluir categoria…
map-category-delete-title = Excluir categoria
map-category-delete-ask = Excluir { $name } e seus grupos? Os marcadores continuam em Meus marcadores.
map-pin-delete = Excluir marcador…
map-pin-delete-ask = Excluir { $name } de vez?
map-delete = Excluir
map-pack-turn-on = Ativar
map-pack-turn-off = Desativar
map-pack-remove-menu = Remover pacote…
map-pack-remove-ask = Remover { $name }? Suas marcações de achado nos marcadores continuam salvas.
map-pack-remove-yes = Remover
map-fold-all = Recolher tudo
map-unfold-all = Expandir tudo
map-new = Novo
map-list-which = Quais marcadores
map-list-all = Todos
map-list-from-packs = Dos pacotes
map-pack-details = Detalhes…
map-pack-compare = Comparar no mapa
map-compare-original = Original
map-compare-with-packs = Com pacotes
map-pack-changes = O que este pacote altera
map-pack-added = Adicionados
map-pack-hidden = Ocultados
map-pack-replaced = Substituídos pelas cópias dele
map-pack-files = Arquivos
map-pack-in-group = { $category } / { $group }
map-pack-groups-pins = { $groups ->
    [0] 0 grupos
    [one] 1 grupo
   *[other] { $groups } grupos
} · { $pins ->
    [0] 0 marcadores
    [one] 1 marcador
   *[other] { $pins } marcadores
}
map-pack-pins = { $count ->
    [0] 0 marcadores
    [one] 1 marcador
   *[other] { $count } marcadores
}
map-pack-files-count = { $icons ->
    [0] 0 ícones
    [one] 1 ícone
   *[other] { $icons } ícones
} · { $media ->
    [0] 0 arquivos de mídia
    [one] 1 arquivo de mídia
   *[other] { $media } arquivos de mídia
}
map-with-key = { $name } ({ $key })
map-keys-map = No mapa
map-find = Buscar
map-sidebar-key = Ctrl B
map-follow-key = F
map-found-key = M
map-teleport-key = T
map-media-turn = Trocar mídia
map-media-turn-key = Shift ← →
map-turn = Girar o mapa
map-turn-key = Q E · Ctrl ou arrastar com a roda
map-north = Norte para cima
map-north-key = N
map-route-track = Rastrear este marcador
map-route-track-key = R
map-route-stop-tracking = Parar rastreio
map-route-next = Próximo pendente
map-route-nearest = Rastrear pendente mais próximo
map-sort = Ordenar
map-sort-default = Padrão
map-sort-nearest = Mais próximos
map-route-stop = Parar
map-route-off = Inicie o jogo para rastrear.
map-route-waiting = Aguardando sua posição
map-side-n = N
map-side-ne = NE
map-side-e = L
map-side-se = SE
map-side-s = S
map-side-sw = SO
map-side-w = O
map-side-nw = NO

## Overlay

overlay-dock-mods = Mods
overlay-dock-map = Mapa
overlay-dock-session = Sessão
overlay-dock-minimap = Minimapa
overlay-dock-nearby = Por perto
overlay-dock-toasts = Notificações
# overlay-dock-full = Full screen
# overlay-dock-restore = Exit full screen
overlay-nearby-sample-name = Marcador de exemplo
overlay-nearby-sample-group = Grupo dele
overlay-nearby-sample-note = A descrição do marcador aparece aqui, em até duas linhas.
overlay-nearby-picture = Mostrar imagem
overlay-nearby-description = Mostrar descrição
overlay-nearby-hotkey = Mostrar atalhos
overlay-nearby-hide-after = Ocultar aviso após
overlay-nearby-never = Nunca
overlay-nearby-seconds = { $n } s
overlay-nearby-radius = Raio
overlay-nearby-metres = ~{ $n } m
overlay-minimap-tag = [ Minimapa ]
overlay-no-live-map = Sem rastreio
overlay-no-live-map-hint = O minimapa só acompanha a posição do jogador se houver um mapa para o jogo e um trainer ativo que leia essa posição.
overlay-ready = Overlay pronto
overlay-ready-open = Pressione para abrir
overlay-found-detail = { $group }, { $name }
overlay-pin-saved = Marcador salvo
overlay-toasts-show-for = Mostrar por
overlay-toasts-sample-map = Mapa de exemplo
overlay-mods-numbers = Mostrar números
overlay-mods-hotkeys = Mostrar atalhos
overlay-mode = Modo
overlay-mode-hint = no jogo, a sobreposição é desenhada dentro da imagem do jogo quando o jogo permite, e o jogo mantém o foco
overlay-mode-over = Sobre o jogo
overlay-mode-in-game = No jogo
overlay-unavailable = Overlay no jogo indisponível
overlay-unavailable-body = Parece que o overlay no jogo não funciona neste jogo pelo Proton. Use o painel remoto no celular ou no navegador do overlay da Steam (Shift+Tab).
overlay-unavailable-off = Desativar overlay neste jogo
overlay-unavailable-ok = OK
overlay-hotkey = Atalho
overlay-hotkey-hint = combine uma tecla com Ctrl, Shift, Alt ou Win; use um atalho que não esteja em uso em outros apps ou mods; só funciona com o jogo em primeiro plano
overlay-minimap-hotkey = Atalho do minimapa
overlay-minimap-hotkey-hint = mostra ou oculta o minimapa; só funciona com o jogo em primeiro plano
overlay-zoom-in-hotkey = Aproximar minimapa
overlay-zoom-in-hotkey-hint = aproxima o minimapa; só funciona com o jogo em primeiro plano
overlay-zoom-out-hotkey = Afastar minimapa
overlay-zoom-out-hotkey-hint = afasta o minimapa; só funciona com o jogo em primeiro plano
overlay-mark-nearby-hotkey = Marcar por perto como achado
overlay-mark-nearby-hotkey-hint = marca como achado o marcador exibido em Por perto
overlay-show-nearby-hotkey = Mostrar por perto no mapa
overlay-show-nearby-hotkey-hint = abre o mapa do overlay no marcador de Por perto
overlay-teleport-nearby-hotkey = Teleportar para marcador por perto
overlay-teleport-nearby-hotkey-hint = leva você até o marcador de Por perto quando o trainer permite
overlay-teleport-back-hotkey = Teleportar de volta
overlay-teleport-back-hotkey-hint = leva você de volta para onde estava antes do último teleporte
overlay-track-next-hotkey = Rastrear próximo pendente
overlay-track-next-hotkey-hint = rastreia o pendente mais próximo e passa para o seguinte a cada toque
overlay-dock-tracking = Rastreio
overlay-tracking-sample = Pressione Rastrear em um marcador para acompanhá-lo aqui
overlay-teleported-back = Onde você estava
overlay-back = Voltar
overlay-settings = Configurações do overlay
overlay-heading-up = Minimapa gira com você
overlay-minimap-nearby = Destacar o marcador por perto
overlay-exclusive-title = Tela cheia exclusiva
overlay-exclusive-body = Em tela cheia exclusiva, o overlay pode não aparecer e o jogo pode acabar minimizado. Para evitar isso, escolha Janela sem bordas nas configurações de vídeo do jogo.
overlay-exclusive-chip = Tela cheia exclusiva: use janela sem bordas
overlay-exclusive-skip = Não mostrar mais
overlay-exclusive-ok = OK
overlay-exclusive-ask-hint = perguntar quando o overlay abre sobre um jogo em tela cheia exclusiva

## Settings

settings = Configurações
settings-appearance = Aparência
# settings-sources = Sources
settings-overlay = Overlay
settings-hotkeys = Atalhos
settings-app = App
settings-resources = Recursos
settings-sync = Sincronização
settings-plugins = Plugins
settings-about = Sobre
# sources-engines = Engines
# sources-folders = Folders
# sources-off-kept = Turning an engine off takes it from every game. What you made with it is kept for when it comes back.
# sources-last-on = One engine stays on
# sources-held = Stop the run first
accent = Destaque
# outdated, English now: Highlights selections and active controls
accent-hint = cor usada só nos indicadores de atividade
sidebar = Barra lateral
sidebar-hint = o que aparece antes do nome do jogo
sidebar-number = Número
sidebar-thumbnail = Miniatura
# badges = Badges
# badges-hint = A game's trainers with two engines on
# badges-text = Text
# badges-dots = Dots
# badges-hidden = Hidden
panels = Painéis
panels-hint = posição do mapa e da sessão em relação aos mods
panels-top = Acima
panels-side = Ao lado
banner = Banner do jogo
banner-hint = a arte do jogo atrás do título
language = Idioma
language-hint = idioma da interface do Impulse
language-system = Sistema
language-option = { $name } ({ $percent }%)
language-override = Substituído
language-folder = Abrir pasta
language-folder-tip = Abrir a pasta locales dos arquivos de tradução
language-export = Exportar
language-export-tip = Cria o arquivo deste idioma para traduzir o que falta, sem sobrescrever
language-reload = Recarregar
language-reload-tip = Recarregar os arquivos de tradução do disco
close-to-tray = Ocultar ao fechar
close-to-tray-hint = fechar a janela só oculta o Impulse; para sair, use o ícone perto do relógio
hide-from-capture = Ocultar na captura
hide-from-capture-hint = capturas de tela, gravações e transmissões não mostram a janela do Impulse
# outdated, English now: hides the window only: the in-game overlay is still captured
hide-from-capture-inside = o overlay dentro do jogo faz parte da imagem do jogo: só a janela do Impulse fica oculta, não o que ele desenha dentro do jogo
# proxy = Proxy
# proxy-hint = for downloads, updates and Drive; empty follows the system's
# proxy-placeholder = host:port
# proxy-refused = Not a proxy address: the last one stays in use
folder-path = caminho da pasta
folder-select = Selecione a pasta
folder-choices = Pastas encontradas
settings-sounds = Sons
sounds-toggle-on = Ligado
sounds-toggle-on-hint = um som que fica mais agudo ao ativar um mod
sounds-toggle-off = Desligado
sounds-toggle-off-hint = um som que fica mais grave ao desativar um mod
sounds-slider = Sliders
sounds-slider-hint = um clique a cada passo, que se repete ao arrastar
sounds-number = Números
sounds-number-hint = um clique quando o valor muda
sounds-button = Botões
sounds-button-hint = um clique ao acionar um mod pelo botão
sounds-selection = Opções
sounds-selection-hint = um som ao trocar de opção
sounds-listen = Ouvir
sounds-choose = Usar outro som (.wav)
sounds-reset = Voltar ao som padrão
sounds-refused = o arquivo não é WAV ou passa de 1 MB
sounds-prompt = Selecione um arquivo WAV

## Look

look-preset = Predefinições
look-preset-hint = Carregar ou salvar um visual
look-preset-default = Padrão
look-preset-oled = Padrão-OLED
look-preset-web = Web
look-name = Nome
look-save = Salvar
look-rename = Renomear
look-delete = Excluir
look-refused-name = Dê um nome
look-refused-full = Muitos visuais salvos: exclua um
look-refused-big = Grande demais para salvar
look-accent-auto = Auto
look-mode = Modo
look-mode-hint = Escuro ou claro
look-mode-dark = Escuro
look-mode-light = Claro
look-style = Estilo
look-style-hint = Suave, ou maiúsculas e molduras estilo HUD
look-style-soft = Suave
look-style-hud = HUD
look-surface = Superfície
look-surface-hint = Como os painéis ficam sobre a página
look-surface-flat = Plana
look-surface-subtle = Sutil
look-surface-glass = Vidro
look-stage = Fundo
look-stage-hint = O que fica atrás de tudo
look-stage-plain = Liso
look-stage-clean = Limpo
look-stage-noisy = Granulado
look-stage-grid = Grade
look-stage-image = Imagem
look-stage-video = Vídeo
look-media = Arquivo
look-media-none = Nenhum arquivo
look-media-choose = Escolher arquivo
look-blur = Desfoque
look-blur-hint = Sobre a imagem, em px
look-fps = FPS máximo
look-fps-hint = Quadros por segundo que o vídeo desenha
look-dim = Escurecimento
look-dim-hint = Quanto a cor da página cobre o fundo
look-density = Densidade
look-density-hint = Espaço ocupado por cada controle
look-density-compact = Compacta
look-density-comfortable = Confortável
look-density-spacious = Espaçosa
look-motion = Movimento
look-motion-hint = Quanto a interface se move
look-motion-none = Nenhum
look-motion-reduced = Reduzido
look-motion-full = Completo
look-theme = Tema
look-layout = Layout
look-color = Cor
look-details = Detalhes
look-advanced = Avançado
look-lightness = Luminosidade do destaque
look-lightness-hint = Quão clara é a cor escolhida
look-chroma = Croma do destaque
look-chroma-hint = Quão viva é a cor
look-hue = Matiz do destaque
look-hue-hint = Posição no círculo cromático
look-contrast = Contraste
look-contrast-hint = Intensidade de destaque dos textos e bordas
look-ground = Base
look-ground-hint = Luminosidade da página
look-lift = Elevação
look-lift-hint = Quanto os painéis se destacam da página
look-pop-lift = Elevação de menus
look-pop-lift-hint = O mesmo para menus e caixas de diálogo
look-tint = Tonalidade
look-tint-hint = Quanto do destaque aparece nos cinzas
look-veil = Véu
look-veil-hint = Cor própria sobre o que está atrás
look-frost = Fosco
look-frost-hint = Desfoque atrás do painel, em px
look-pop-veil = Véu de menus
look-pop-veil-hint = O mesmo para menus e caixas de diálogo
look-pop-frost = Fosco de menus
look-pop-frost-hint = E o desfoque deles
look-lens = Lente
look-lens-hint = Quanto a borda distorce o que está atrás
look-radius = Arredondamento
look-radius-hint = Raio dos cantos arredondados, em px
look-text = Tamanho do texto
look-text-hint = Texto principal, em px
look-nose = Seta
look-nose-hint = Faz o menu apontar para o alvo
look-font = Fonte da interface
look-mono = Fonte monoespaçada
look-font-default = Padrão
look-font-list = Fontes instaladas
look-colors = Cores
look-colors-hint = #RRGGBB, vazio para derivar
look-color-page = Página
look-color-text = Texto
look-color-success = Sucesso
look-color-warning = Aviso
look-color-danger = Perigo
look-color-info = Info
look-color-unset = Derivada
look-file = Arquivo do tema
look-file-hint = O visual em JSON
look-copy = Copiar JSON
look-paste = Colar JSON
look-reset = Redefinir

## Remote

remote = Painel remoto
remote-open = Painel remoto: controlar o Impulse pelo celular
remote-switch = Acesso pelo celular
remote-hint = permite controlar o Impulse pelo celular na mesma rede
remote-address = Endereço
remote-address-hint = escaneie o QR Code com a câmera do celular; vale para um pareamento e muda a cada cinco minutos
# remote-copy-link = copy the pairing link
remote-failed = nenhum endereço de rede disponível para o painel
# remote-network = Network
# remote-network-hint = the one the phone is on
# remote-network-auto = Automatic
# remote-network-auto-on = Automatic ({ $network })
# remote-network-adapter = { $adapter } · { $address }
# remote-network-lost = Not on this PC now
# remote-network-lost-on = Not on this PC now: serving on { $network }
remote-devices = Dispositivos
remote-devices-hint = celulares e navegadores pareados; remover o acesso desconecta o dispositivo na hora
remote-no-devices = nenhum dispositivo pareado
remote-device = dispositivo { $number }
# $client: the app or browser it paired through, by its own name (Chrome, Impulse).
# remote-device-via = { $client } · device { $number }
remote-unknown-device = Navegador
remote-revoke = Remover
remote-trust = A conexão usa HTTP sem criptografia. Quem está na mesma rede pode ver o tráfego. Use só em redes confiáveis.
remote-blocked = O Firewall do Windows bloqueia celulares
remote-blocked-body = Libere o Impulse em redes privadas: o Windows vai pedir permissão de administrador.
remote-allow = Liberar no firewall
remote-allowing = Aguardando o Windows
remote-allow-failed = A regra do firewall não foi adicionada: veja o log.
remote-public = Esta rede é Pública
remote-public-body = O Windows bloqueia celulares em rede Pública: mude para Privada se você confia nela.
remote-network-settings = Configurações de rede
# remote-app = Impulse for Android
# remote-app-body = Scans the code and keeps the screen on
# remote-app-get = Get the app
remote-tips = Se o celular não conectar
remote-tip-network = Conecte o celular à mesma rede do PC, sem usar dados móveis, Wi-Fi de convidados ou VPN.
remote-tip-firewall = O Firewall do Windows pode bloquear o Impulse sem avisar, principalmente em redes públicas. Mude o perfil para uma rede privada ou libere o Impulse em Segurança do Windows > Firewall e proteção de rede > Permitir um aplicativo pelo firewall.
remote-tip-isolation = Alguns roteadores impedem que os dispositivos do Wi-Fi se comuniquem. Desative o isolamento de AP ou de cliente no roteador, ou tente outra rede.
remote-note-changed = A lista mudou. Tente de novo.
remote-note-not-live = Inicie o jogo primeiro.
remote-note-busy = Já tem uma sessão em andamento ou a lista de mods ainda não carregou.
remote-note-nothing-on = Ative alguns mods primeiro.
remote-note-name = Dê um nome à coleção primeiro.
remote-note-full = Muitas coleções para este trainer.
# remote-start-busy = Another run is on.
# remote-start-not-installed = Not installed on this PC.
# remote-start-not-hosted = Only the game Impulse was started for can run here.
# remote-start-no-trainer = The trainer is not loaded yet.
# remote-start-not-running = Start the game on the PC first.
# remote-run-ended = The run stopped: { $why }. Mods may stay on until the game restarts.

## Plugins

plugins-install = Instalar
plugins-install-hint = selecione uma pasta ou um .zip com um manifest.json e confirme as permissões
plugins-folder = Pasta
plugins-zip = ZIP
plugins-pick-folder = Selecione a pasta do plugin
plugins-pick-zip = Selecione o .zip do plugin
plugins-none = nenhum plugin instalado
plugins-approve-title = Instalar { $name } { $version }?
plugins-replaces = substitui a versão { $version }
plugins-hosts = Acessa
plugins-links = Abre links em
plugins-no-hosts = nenhum
plugins-new = Novo
plugins-sandbox = O plugin roda isolado e só pode acessar os endereços da lista. Instale apenas plugins confiáveis.
plugins-approve = Aprovar
plugins-cancel = Cancelar
plugins-version = versão { $version } · { $size } em disco
plugins-remove = Remover
plugins-value = valor

## Resources

media-pictures = Imagens
media-pictures-hint = artes dos jogos e imagens dos marcadores
media-tiles = Imagens do mapa
media-tiles-hint = imagens de fundo dos mapas já abertos
media-videos = Vídeos
media-videos-hint = vídeos dos marcadores
resources-reading = Calculando uso...
resources-in-use = Em uso
resources-in-use-hint = tudo o que o Impulse guarda neste PC
resources-clear = Limpar
resources-on-restart = Ao reiniciar
resources-clears-on-restart = Limpeza ao reiniciar
resources-clear-caches = Limpar todos os caches
resources-clear-caches-hint = mantém os dados listados abaixo
resources-clear-all = Limpar tudo
resources-limit = Limite de mídia
resources-limit-hint = ao passar do limite, o Impulse apaga as mídias que estão há mais tempo sem uso
resources-limit-500m = 500 MB
resources-limit-1g = 1 GB
resources-limit-2g = 2 GB
resources-limit-5g = 5 GB
resources-limit-none = Nenhum
resources-kept = Preservados
resources-progress = Progresso nos mapas
resources-progress-hint = marcadores já encontrados e marcadores pessoais
resources-synced = sincronizado
resources-hotkeys = Atalhos
resources-hotkeys-hint = combinações de teclas configuradas
resources-logs = Logs
resources-logs-hint = até dois arquivos, disponíveis na tela de log
resources-reset = Redefinir
resources-reset-title = Redefinir atalhos
resources-reset-ask = Todas as teclas que você definiu voltam para o padrão do trainer.
resources-data-folder = Pasta de dados
resources-open = Abrir
resources-map-delete = Excluir
resources-map-shown = Na tela
resources-delete-title = Excluir os dados deste mapa?
resources-delete-ask = { $name }: o que você achou, seus marcadores, grupos e pacotes serão excluídos deste PC.
resources-unused = Imagens e clipes sem uso
resources-unused-hint = nenhum marcador aponta para eles
resources-clean-up = Limpar
resources-bytes = { $size } B
resources-kilobytes = { $size } KB
resources-megabytes = { $size } MB
resources-gigabytes = { $size } GB
resources-terabytes = { $size } TB

## Log

log-title = Log
log-error = Erro
log-warn = Aviso
log-info = Info
log-debug = Debug
log-filter = filtrar log
log-follow = Seguir
log-copy-all = Copiar tudo
log-copy = Copiar { $count }
log-copied = Copiado
log-clear = Limpar
log-folder = Pasta
log-detail-empty = Clique em uma linha para ler e selecionar o log completo

## About

about-version = Versão { $version }
about-tagline = Gratuito e de código aberto
about-intro = O Impulse é feito por uma pessoa só, no tempo livre. É gratuito e de código aberto. Uma estrela, um relato de bug ou um café ajudam a manter o projeto vivo.
about-github = GitHub
about-github-hint = leia o código, acompanhe as versões e deixe uma estrela para mais gente encontrar
about-star = Estrela
about-discord = Discord
about-discord-hint = tire dúvidas, peça um jogo ou um recurso e converse com outros usuários
about-join = Entrar
about-bug = Achou um bug?
about-bug-hint = abra uma issue com o que aconteceu e o que você esperava; o Log da barra de status ajuda
about-report = Reportar
about-support = Apoiar o Impulse
about-support-hint = gratuito e de código aberto; um café paga o tempo de cada atualização
about-coffee = Pagar um café
about-contact = Contato
about-contact-hint = para qualquer outro assunto ou algo privado: { $address }
about-email = E-mail
alpha = Alpha
plugins-alpha-hint = os plugins são experimentais; o formato pode mudar e um plugin pode parar de funcionar após uma atualização

## Updates

update-title = Atualizações
update-state-idle = versão { $version }
update-state-current = você está na versão mais recente, { $version }
update-state-skipped = a versão { $version } foi ignorada: Verificar a oferece de novo
update-state-checking = procurando atualizações...
update-state-available = a versão { $version } está disponível
# update-state-available-unreached = version { $version } is available, but the release feed could not be reached
update-state-downloading = baixando a { $version }...
update-state-ready = a { $version } está pronta: reinicie o Impulse para instalá-la
update-check-failed = não foi possível acessar a lista de versões
update-install-failed = não foi possível instalar a atualização
update-check = Verificar
update-changelog = Novidades
update-channel = Canal de atualização
update-channel-hint = as pré-versões chegam antes e podem ser instáveis; voltar para o estável nunca instala uma versão anterior
update-channel-stable = Estável
update-channel-pre = Pré-versão
update-auto = Procurar atualizações
update-auto-hint = ao iniciar e a cada poucas horas; só a lista de versões é pedida, nada sobre você é enviado
update-title-available = Atualização disponível
update-title-new = Novidades da { $version }
update-from-to = da { $current } para a { $latest }
update-later = Depois
update-skip = Pular esta versão
update-restart = Reiniciar agora
update-close = Fechar
update-busy = um trainer está em execução: a atualização é instalada quando você fechar o Impulse
update-no-notes = sem notas da versão
update-chip-available = Atualizar { $version }
update-chip-downloading = Baixando...
update-chip-ready = Reiniciar para atualizar
update-changelog-hint = o que mudou em cada versão
update-open = Abrir

## Help

help = Ajuda
help-filter = buscar na ajuda
help-tour = Tour
help-start = Iniciar
help-no-match = Nada encontrado: pergunte no Discord
tour-next = Próximo
tour-done = Concluir
tour-back = Voltar
tour-skip = Pular etapa
tour-exit = Encerrar tour
tour-missing = Não está na tela: pule esta etapa ou encerre o tour.
tour-onboarding-title = Primeiros passos
tour-onboarding-keywords = começar início básico visão geral onde tour boas-vindas
tour-onboarding-search = Encontre aqui qualquer jogo com trainer, ou pressione Ctrl K em qualquer tela.
# tour-onboarding-search-own = Find your games here, or press Ctrl K anywhere.
tour-onboarding-add = Algum jogo faltando na lista? Adicione aqui pelo executável dele.
tour-onboarding-links = Entre no nosso Discord para acompanhar as novidades, relate bugs no GitHub ou apoie o Impulse como patrocinador.
tour-onboarding-log = Algo deu errado? O log aqui mostra o motivo. Anexe-o ao abrir uma issue.
tour-onboarding-hotkey = Prefere outra tecla? Clique no atalho do mod e pressione as teclas que quiser.
tour-onboarding-hotkeys = Os atalhos funcionam com o jogo aberto. Para mudar um, abra um jogo e clique no atalho do mod.
tour-onboarding-settings = Abra as Configurações para ajustar overlay, atalhos, sons, idioma e visual do Impulse.
tour-onboarding-remote = Controle os mods pelo celular ou pelo navegador no overlay da Steam.
tour-onboarding-help = Precisa de ajuda? Os tours e respostas ficam aqui, e F1 também abre esta tela.
tour-map-title = O mapa
tour-map-view = Escolha aqui o que o mapa mostra, ou salve os filtros escolhidos como uma visualização para voltar a eles em um clique. Os pacotes também podem trazer visualizações próprias.
tour-map-menus = Clique com o botão direito em uma linha para mostrar só esse grupo, marcar todos os marcadores dele como achados ou editar um grupo que você criou. Clique com o botão direito no mapa para adicionar seu marcador ali, ou teleportar até lá quando o trainer permitir.
tour-map-layers = Mude o estilo do mapa e escolha o que ele exibe.
tour-map-more = Este menu reúne marcadores na sua posição, pacotes e as teclas do mapa. Abra para continuar.
tour-map-pin-here = Com o jogo rodando, marque onde você está, com foto se quiser. Os dois têm atalhos que também funcionam dentro do jogo.
tour-map-packs = O mapa está desatualizado ou faltando detalhes? Um pacote de outro jogador adiciona os marcadores dele, oculta os que sumiram do jogo e move os que mudaram de lugar. Importe um aqui ou exporte o seu para compartilhar. Você pode desativar um pacote a qualquer momento, e seus próprios marcadores continuam iguais.
tour-map-again = Você pode refazer este tour aqui a qualquer momento.
answer-missing-game-title = Meu jogo não está na lista
# outdated, English now: Impulse lists the games your launchers know. For a game installed elsewhere, click + Add and pick its executable.
answer-missing-game-body = O Impulse lista os jogos que seus launchers conhecem. A busca (Ctrl K) encontra qualquer jogo com trainer; Adicionar jogo aceita jogos instalados em outro lugar pelo executável.
answer-missing-game-keywords = não encontrado faltando lista adicionar exe executável detectar instalado
answer-hotkeys-title = Os atalhos não funcionam
answer-hotkeys-body = Os atalhos só funcionam com o trainer rodando. Em Configurações, Atalhos: confira se estão ativados; No jogo só funciona com o jogo em primeiro plano.
answer-hotkeys-keywords = atalhos teclas teclado não funciona
answer-overlay-title = O overlay não aparece
answer-overlay-body = Em tela cheia exclusiva, o overlay pode não aparecer: mude o jogo para janela sem bordas. As opções do jogo (⋯) alternam o overlay entre no jogo e sobre o jogo.
answer-overlay-keywords = overlay hud não aparece invisível tela cheia exclusiva janela sem bordas

## Wand

wand-store-maps = Mapas
wand-store-maps-hint = marcadores, regiões e ícones
wand-store-catalog = Catálogo
wand-store-catalog-hint = jogos e nome da conta
wand-store-trainers = Trainers
wand-store-trainers-hint = listas de mods
wand-store-trainer-files = DLLs dos trainers
wand-store-trainer-files-hint = DLLs dos trainers baixadas da CDN
wand-store-browser = Navegador
wand-store-browser-hint = cache do WebView2
# wand-engine = Wand trainers
# wand-engine-hint = Trainers from Wand's catalog, run by Wand's runtime. Needs your Wand account and its components.
# wand-engine-tag = Wand
# wand-engine-about = Trainers from Wand's catalog for thousands of games, with release notes, a check of your game's build, maps with your position and the in-game overlay.
# wand-engine-needs-account = your Wand account
# wand-engine-needs-parts = Wand's components, downloaded when you press Download
wand-folder = Pasta do Wand
wand-folder-hint = onde ficam os arquivos dos trainers
wand-folder-empty = esta pasta não tem arquivos de trainer do Wand
wand-folder-unset = os arquivos de trainer do Wand estão faltando
wand-part-files = Arquivos de trainer
wand-part-files-site = Instale o Wand pelo site oficial e faça login lá (recomendado)
wand-part-files-about = Arquivos do Wand que rodam os trainers, cerca de 70 MB
wand-part-browser = WebView2 Runtime
wand-part-browser-about = Navegador da Microsoft usado para fazer login, cerca de 300 MB
# tables-name = Cheat tables
# tables-kind = Cheat Engine table
# tables-kind-about = A table is a .CT file players share. Your own Cheat Engine runs it, hidden; it may not fit every game version.
# tables-kind-off = Off restores the game's code, not values a mod wrote
# tables-engine = CE tables
# tables-engine-hint = Tables you import or plugins bring, run by your own Cheat Engine, hidden. Needs Cheat Engine installed.
# tables-engine-tag = CE
# tables-engine-about = Tables players share (.CT files) for games no catalog covers, or better trainers. Your own Cheat Engine runs them, hidden.
# tables-engine-needs-install = Cheat Engine, installed by you
# tables-engine-needs-tables = tables you download, or a plugin that brings them
# tables-folder = Cheat Engine folder
# tables-folder-hint = where cheat tables' Cheat Engine is copied from
# tables-folder-empty = no Cheat Engine in this folder
# tables-folder-ours = this is Impulse's own copy, pick the Cheat Engine install
# tables-part-about = runs cheat tables, about 90 MB
# tables-part-site = Download it from its maker's site
# tables-read-failed = Cheat Engine could not read this table
# tables-not-a-table = not a Cheat Engine table
# tables-step-checked = File checked
# tables-step-checked-detail = a Cheat Engine table, { $count } records
# tables-step-copying = Copying Cheat Engine for Impulse
# tables-step-copying-detail = once, the first time only
# tables-step-reading = Reading the table
# tables-step-reading-detail = about a second
# tables-taken = This file is already the table { $name }
# tables-changed = This table changed since the file was checked
# tables-ce-closed = Cheat Engine closed
# tables-set-refused = The table may not fit this game version
# tables-unreached = Not reached yet: play on and try again
# tables-ungrouped = General
# tables-freeze = Freeze
# tables-unsupported-lua = Lua
# tables-unsupported-text = text
# tables-unsupported-bytes = byte array
# tables-unsupported-other = another kind
# tables-lua-about = { $count ->
#     [one] One record of { $name } runs Lua
#    *[other] { $count } records of { $name } run Lua
# }. Lua can do anything on this PC that you can. Trust this table only if you trust where it came from.
# tables-trust-changed = This table changed meanwhile
wand-files-unsigned = um arquivo baixado não tem assinatura da WeMod
wand-browser-unfinished = o instalador do WebView2 não terminou
wand-category-challenge = Mods de desafio
wand-category-enemies = Inimigos
wand-category-game = Jogo
wand-category-inventory = Inventário
wand-category-physics = Física
wand-category-player = Jogador
wand-category-stats = Atributos
wand-category-teleport = Teleporte
wand-category-vehicles = Veículos
wand-category-weapons = Armas
wand-signed-out = sua sessão do Wand expirou: faça login de novo
wand-not-installed = você não fez login no Wand
wand-login-refused = e-mail, nome de usuário ou senha incorretos
wand-login-unchecked = a verificação de segurança não foi aceita, tente de novo
wand-login-unfinished = a verificação de segurança não foi concluída, tente de novo
wand-form-google = Uma conta criada com o Google ainda não tem senha: redefina para criar uma.
wand-form-wine = Ou copie %APPDATA%\wemod de um PC Windows com login no Wand para ~/.local/share/impulse/Roaming/wemod e abra de novo.
wand-probe-failed = o teste de conexão com o Wand também falhou. Verifique sua conexão e as configurações de VPN ou proxy
wand-probe-ok = o teste de conexão com o Wand funcionou, mas a solicitação à API falhou por um motivo desconhecido
wand-proxy-missing = a pasta do Wand não tem o GameLauncher.exe, atualize o Wand ou defina a pasta atual dele
wand-proxy-failed = não foi possível preparar o jogo para iniciar sem o anti-cheat
wand-proxy-restart = o anti-cheat do jogo está em execução: feche o jogo e inicie-o com o trainer
wand-service-silent = o serviço do Wand não respondeu, atualize o Wand ou defina a pasta atual dele
# wand-service-taken = another trainer is still running in the game: restart the game, then try again
wand-activate-unsupported = este trainer precisa do modo de carregamento próprio do Wand, que ainda não é suportado
wand-trainer-file-missing = arquivo do trainer não encontrado (404): abra o jogo de novo ou execute o trainer uma vez no Wand

## Panel

panel-drawer-close = Fechar
panel-search-clear = Limpar a busca
panel-link-open = Online
panel-link-connecting = Conectando
panel-link-lost = Offline
panel-connection-title = Conexão
panel-connection-pairing = Para parear outro dispositivo, clique no ícone de celular no topo do Impulse e escaneie o QR Code com o dispositivo que quer conectar.
# outdated, English now: The language and the theme follow Impulse.
panel-connection-follows = O painel usa o mesmo idioma e a mesma cor de destaque do Impulse.
# panel-connection-address = PC
# panel-connection-link = Link
# panel-connection-since = Since
# panel-link-lost-body = Link lost. The mods wait until Impulse answers again.
panel-placeholder-refused = Falha no pareamento
panel-placeholder-refused-body = O código já foi usado, expirou ou atingiu o limite de tentativas. Escaneie o QR Code do Impulse de novo.
panel-placeholder-outdated = Recarregue a página
panel-placeholder-outdated-body = O Impulse foi atualizado. Recarregue a página para continuar.
panel-placeholder-reload = Recarregar
panel-placeholder-offline = Sem conexão
# panel-offline-step-1 = Open Impulse on your PC.
# panel-offline-step-2 = Click the phone button in its title bar.
# panel-offline-step-3 = Turn phone access on and scan the QR code.
# panel-offline-step-4 = Keep this device on the same network.
panel-placeholder-connecting = Conectando ao Impulse
panel-placeholder-pick = Escolha um jogo
panel-placeholder-pick-body = Abra a biblioteca e escolha um jogo.
panel-placeholder-browse = Abrir a biblioteca
panel-library-title = Biblioteca
panel-library-count = { $count ->
    [0] { $count } jogos
    [one] { $count } jogo
   *[other] { $count } jogos
}
panel-library-search = Buscar jogos
panel-library-playing = Em jogo
panel-library-favorites = Favoritos
panel-library-all = Todos os jogos
# panel-library-live = Live
panel-library-no-match = Nenhum jogo encontrado para “{ $query }”
panel-library-empty = A biblioteca está vazia.
panel-game-start = Iniciar o jogo e o trainer
panel-game-stop = Parar o trainer
panel-game-favorite = Adicionar aos favoritos
panel-game-unfavorite = Remover dos favoritos
panel-run-idle = Trainer parado
panel-run-starting = Iniciando
panel-run-live = Trainer ativo
panel-run-stopping = Parando
# outdated, English now: Failed
panel-run-failed = Falha ao iniciar
# panel-run-start = Start
# panel-run-stop = Stop
# panel-session = Session
# panel-session-on = { $on }/{ $toggles } on
panel-sheet-none = Ainda sem trainer
panel-sheet-none-body = Este jogo ainda não tem trainer. Quando sair um, o Impulse avisa na biblioteca.
panel-sheet-pending = Carregando a lista de mods
panel-sheet-failed = Lista de mods não baixada
panel-sheet-search = Buscar mods
panel-sheet-start-first = Inicie o jogo para usar os mods.
panel-sheet-no-match = Nenhum mod encontrado para “{ $query }”
# panel-sheet-refused = { $count ->
#     [one] 1 mod did not apply: the trainer may not fit this game version
#    *[other] { $count } mods did not apply: the trainer may not fit this game version
# }
# panel-sheet-refused-body = They are marked below for this session.
panel-sheet-matches = { $count ->
    [0] { $count } resultados
    [one] { $count } resultado
   *[other] { $count } resultados
}
panel-section-mods = { $count ->
    [0] { $count } mods
    [one] { $count } mod
   *[other] { $count } mods
}
# panel-section-unsupported = { $count } not supported: { $kinds }
# panel-section-unsupported-found = { $count } not supported
panel-cheat-pin = Fixar { $name }
panel-cheat-unpin = Tirar { $name } dos fixados
# panel-cheat-keys = Hotkeys: { $keys }
# panel-off = Off
# panel-on = On
# panel-cheat-waits = Turn on { $name } first
# panel-cheat-unsupported = Not supported
# panel-cheat-refused = Not applied
# panel-cheat-sent = Sent { $value }
panel-actions-reset = Resetar
panel-actions-collect = Coleção
panel-actions-forget = Excluir a coleção { $name }
# panel-collections-title = Collections
# panel-collections-none = No collections
# panel-forget-title = Delete the collection { $name }?
# panel-forget-body = The mods stay as they are.
# panel-forget-confirm = Delete
# panel-reset-title = Turn every mod off?
# panel-reset-body = Every mod goes off now. Pins and collections stay.
# panel-cancel = Cancel
panel-collect-title = Nova coleção
panel-collect-tip = Salva os mods ativos em uma coleção.
panel-collect-name = Nome
panel-collect-save = Salvar
panel-control-press = Ativar
panel-control-apply = Aplicar
# panel-control-send = Send
# panel-control-value-placeholder = value
# panel-control-staged = Not applied
panel-control-value = { $name }: valor
panel-control-decrease = Diminuir { $name }
panel-control-increase = Aumentar { $name }
panel-control-no-options = Sem opções
# panel-notes = Notes
# panel-note-dismiss = Dismiss
# panel-scan = Scan QR code

## Android app

# android-pair-title = Pair with your PC
# android-pair-body = In Impulse on your PC, click the phone button in the title bar and scan its QR code.
# android-scan = Scan QR code
# android-scan-prompt = Point at the QR code in Impulse
# android-scan-wrong = Not an Impulse QR code
# android-connecting = Connecting to Impulse
# android-unreachable-title = Can't reach Impulse
# android-unreachable-body = Check that Impulse is open with phone access on, on the same network.
# android-retry = Retry
# android-camera-off-title = No camera access
# android-camera-off-body = Allow the camera in settings to scan the QR code.
# android-network-off-title = No local network access
# android-network-off-body = Allow nearby devices in settings to reach your PC.
# android-settings = Open settings
# android-webview-old-title = Update Android System WebView
# android-webview-old-body = This version is too old to show the panel.
# android-update = Update

## SYNC
sync-title = Mantenha seus mapas em todos os PCs
sync-intro = Entre com o Google uma vez. Os marcadores achados e os que você criou acompanham você em qualquer PC com o Impulse.
sync-connect = Conectar Google Drive
sync-reconnect = Reconectar
sync-waiting = Conclua o login no seu navegador.
sync-open-again = Abrir navegador de novo
sync-cancel = Cancelar
sync-refused = Nada foi conectado.
sync-not-connected = O login não funcionou. Tente de novo.
sync-unreachable = Não foi possível acessar o Google Drive.
sync-note-folder = Só uma pasta oculta do próprio Impulse no seu Drive. Seus outros arquivos ficam fora de alcance.
sync-note-newest = A alteração mais recente prevalece, marcador por marcador, sem perguntas.
sync-note-disconnect = Desconecte quando quiser. O que foi sincronizado continua neste PC.
sync-kept = Sincronizado
sync-kind-maps = Progresso nos mapas e marcadores
sync-kind-maps-hint = marcadores achados, seus marcadores, grupos, ícones
sync-kind-files = Imagens e clipes
sync-kind-files-hint = as mídias dos seus marcadores
# sync-kind-keys = Hotkeys
# sync-kind-keys-hint = the app's and each trainer's keys
sync-connected = Google Drive, conectado
sync-disconnect = Desconectar
sync-state-synced = Sincronizado
sync-state-synced-now = Sincronizado agora mesmo
sync-state-synced-minutes = Sincronizado há { $n } min
sync-state-synced-hours = Sincronizado há { $n } h
sync-state-syncing = Sincronizando
sync-state-unchecked = Ainda não sincronizado
sync-state-offline = Offline
sync-state-signed-out = Entre de novo
sync-state-full = Google Drive cheio
sync-state-failed = Falha na última sincronização
sync-about-synced = verifica a cada poucos minutos e quando você muda algo
sync-about-manual = a sincronização automática está desativada
sync-about-checking = verificando o Google Drive
sync-about-progress = mapa { $done } de { $of }
sync-about-files = imagens e clipes, { $done } de { $of }
sync-about-writing = salvando no Google Drive
sync-about-offline = as alterações esperam aqui até a rede voltar
sync-about-offline-manual = pressione Sincronizar agora quando a rede voltar
sync-about-failed = tentando de novo em alguns minutos
sync-about-failed-manual = pressione Sincronizar agora para tentar de novo
sync-about-unchecked = pressione Sincronizar agora para enviar o que mudou aqui
sync-about-pending = a primeira verificação ainda não rodou
sync-signed-out-title = O Google não aceita mais o login salvo.
sync-signed-out-hint = Nada se perdeu: as alterações aguardam neste PC.
sync-full-title = O Google Drive está cheio.
sync-full-hint = Nada sincroniza até haver espaço.
sync-files-full-hint = Imagens e clipes aguardam espaço. Progresso e marcadores continuam sincronizando.
sync-now = Sincronizar agora
sync-in-drive = No Google Drive
sync-in-drive-hint = tudo o que o Impulse guarda lá
sync-in-drive-of = tudo o que o Impulse guarda lá, dos seus { $size }
sync-auto = Sincronizar automaticamente
sync-auto-hint = ao alterar algo, ao iniciar e a cada poucos minutos
sync-stays = Fica em cada PC: câmera e visualização, instalações, janela.
sync-privacy = Política de privacidade
