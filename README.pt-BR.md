<h1 align="center">
  <img src="assets/icons/svg/app.svg" alt="Logo do WinRust:RE" width="72" valign="middle"> WinRust:RE
</h1>

<p align="center">
  <img alt="Windows 10 e 11, x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-14b8a6?style=flat-square&logo=windows&logoColor=white&labelColor=0f172a">
  <img alt="Escrito em Rust, edição 2024" src="https://img.shields.io/badge/Rust-2024%20edition-14b8a6?style=flat-square&logo=rust&logoColor=white&labelColor=0f172a">
  <img alt="Licença MIT ou Apache-2.0" src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-14b8a6?style=flat-square&labelColor=0f172a">
  <a href="https://github.com/limeflash/winrust-re/releases/latest"><img alt="Última versão" src="https://img.shields.io/github/v/release/limeflash/winrust-re?style=flat-square&label=release&color=14b8a6&labelColor=0f172a"></a>
  <a href="https://github.com/limeflash/winrust-re/releases"><img alt="Downloads de todas as versões" src="https://img.shields.io/github/downloads/limeflash/winrust-re/total?style=flat-square&color=14b8a6&labelColor=0f172a"></a>
  <a href="https://github.com/limeflash/winrust-re/stargazers"><img alt="Estrelas no GitHub" src="https://img.shields.io/github/stars/limeflash/winrust-re?style=flat-square&color=14b8a6&labelColor=0f172a"></a>
</p>

<p align="center">
  <sub><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.ja.md">日本語</a> · Português (Brasil) · <a href="README.zh.md">简体中文</a></sub>
</p>

<h2 align="center">Sua área de trabalho do Windows, refeita em Rust.</h2>

<p align="center">
  A barra de tarefas, o Iniciar, o Explorador de Arquivos, as Configurações, o Gerenciador de Tarefas e a Pesquisa do Windows, refeitos como pequenos programas nativos desenhados na GPU, e mais um terminal nosso e seis programas opcionais do Windows. Sem .NET, sem WebView: toda janela abre em dezenas de milissegundos, todas seguem o mesmo design, claro ou escuro, e tudo o que o instalador muda volta com um botão.
</p>

<h3 align="center"><a href="https://github.com/limeflash/winrust-re/releases/latest"><ins>Baixar o WinRust:RE</ins></a> &nbsp;·&nbsp; <a href="#instalação"><ins>Instalação</ins></a> &nbsp;·&nbsp; <a href="#recursos"><ins>Fazer o tour →</ins></a></h3>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/hero-light.webp">
    <img src="docs/screenshots/hero.webp" width="960" alt="O Iniciar do WinRust:RE cobrindo a tela: três áreas de trabalho no topo, o campo de busca, abas de apps, uma grade de apps com pastas, os arquivos abertos por último e a barra embaixo">
  </picture>
</p>

<p align="center"><sub>Todas as imagens desta página são desenhadas pelos próprios programas, sem janela, a partir dos dados de demonstração (<a href="scripts/readme-shots.py">scripts/readme-shots.py</a>), e seguem o tema do seu GitHub.</sub></p>

<p align="center">Começou como um fork do WinRust e hoje é um projeto próprio. <a href="#winrustre-e-winrust">Como os dois se relacionam →</a></p>

> [!WARNING]
> O WinRust:RE desliga a Pesquisa do Windows, esconde a barra de tarefas e pode substituir o Explorer como shell. O exe não tem assinatura de código, então o SmartScreen vai avisar. Um ponto de restauração é criado antes da instalação se a Proteção do Sistema estiver ativa, e toda mudança é desfeita na desinstalação, mas teste primeiro num PC reserva ou numa VM.
>
> **Baixe somente pelo [GitHub Releases](https://github.com/limeflash/winrust-re/releases).** O WinRust:RE não tem site: `winrust.com` não é nosso.

## Recursos

<table>
<tr>
<td width="50%" valign="middle">

### O Iniciar em tela cheia

Aperte Win e o Iniciar ocupa a tela: suas áreas de trabalho no topo, uma busca por apps, arquivos e configurações, e abas de apps que você mesmo monta. Solte um app sobre outro para criar uma pasta.

[Código →](plugins/topbar/src/ui/start_panel.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/start-light.webp"><img src="docs/screenshots/start.webp" width="100%" alt="O Iniciar enquanto você escolhe os apps de uma aba chamada Craft: uma grade de apps, oito deles marcados, o campo de busca acima e um botão Done"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Ou um Iniciar compacto

Os mesmos apps, abas e busca num cartão acima da barra, com uma só chave nas configurações da barra. A lista de todos os apps pode manter as pastas do menu Iniciar do Windows, nos dois tamanhos.

[Código →](plugins/topbar/src/ui/start_panel/compact.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/start-compact-light.webp"><img src="docs/screenshots/start-compact.webp" width="100%" alt="O Iniciar compacto como um cartão acima da barra: o campo de busca, abas de apps, uma grade de apps com pastas, os arquivos abertos por último e a conta"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Uma barra do seu jeito

Escolha Classic, Floating ou Dock, na borda de baixo, da esquerda ou da direita de cada monitor, e arraste os fixados para reordenar. Sobre um vídeo em tela cheia, pare o ponteiro na borda e ela aparece. Uma Dynamic Island opcional mostra o que está tocando, o relógio e o próximo lembrete, e ao lado de uma janela maximizada ela se recolhe numa linha fina. Apps que não cabem ganham ícones menores e depois vão para o "+N"; solte arquivos no botão de um app para abri-los nele. Janelas encaixadas lado a lado voltam juntas pela prévia de um app, e você escolhe o que há no menu do botão direito da barra. As configurações da barra mostram na hora o que cada chave muda, acham qualquer opção pelo nome e devolvem uma página aos valores iniciais, o que também dá para desfazer.

[Código →](plugins/topbar)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/bar-light.webp"><img src="docs/screenshots/bar.webp" width="100%" alt="As configurações da barra em What to show: seções com ícones à esquerda, abas acima, uma amostra viva da barra em que se clica nos ícones e chaves para busca, visão de tarefas e medidores do PC"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Uma barra de vidro

Ligue e a área de trabalho aparece desfocada através da barra: três densidades, quatro tamanhos de ícone no dock, ícones que sobem sob o ponteiro e, se quiser, um campo de busca. Ela fica sólida numa sessão remota, com a transparência do Windows desligada e, se preferir, na bateria.

[Código →](plugins/topbar/src/glass.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/glass-light.webp"><img src="docs/screenshots/glass.webp" width="100%" alt="A página Glass das configurações da barra sobre um dock de vidro num papel de parede de mar: uma amostra viva do dock, a chave do vidro, densidade, tom, borda iluminada e sem desfoque na bateria"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Configurações rápidas

Wi-Fi, Bluetooth, luz noturna, som, o que está tocando e a bateria ficam a um clique na barra. Arraste um bloco para onde quiser; o painel lembra a ordem. O Bluetooth tem uma página própria com a carga de cada dispositivo, e a VPN, a intensidade da luz noturna e o mixer de volume também estão ali.

[Código →](plugins/topbar/src/ui/quick_popup.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/quick-light.webp"><img src="docs/screenshots/quick.webp" width="100%" alt="Configurações rápidas sobre a ponta direita da barra, com o bloco Dark style levantado e levado à segunda posição enquanto os outros escurecem"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Calendários ao lado do relógio

Cole o endereço iCal de um calendário do Google, iCloud ou Outlook, ou qualquer feed .ics, e os eventos do dia ficam ao lado dos lembretes. Só leitura; os endereços ficam criptografados no seu PC.

[Código →](plugins/topbar/src/calendars.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/calendar-light.webp"><img src="docs/screenshots/calendar.webp" width="100%" alt="O painel do calendário sobre o relógio: um mês com marcas nos dias, os eventos de hoje de um calendário de trabalho e de um de família e um campo para lembrete"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Histórico da área de transferência

Sem o Explorer como shell, Win+V abre até 25 textos, links, códigos e imagens. Fixe o que quiser guardar e cole com um clique. Tudo fica na memória, e cópias que um programa marca como privadas são ignoradas.

[Código →](plugins/topbar/src/ui/clip_panel.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/clipboard-light.webp"><img src="docs/screenshots/clipboard.webp" width="100%" alt="O cartão da área de transferência com três itens: um link, uma imagem de 1920 por 1080 e uma nota, e o botão Clear all"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Um terminal em blocos

Cada comando volta como um bloco com a pasta, o branch, o código de saída e uma sugestão "Did you mean". Divida a janela em painéis, busque na saída e ache qualquer ação na paleta (Ctrl+Shift+P).

[Código →](plugins/rust-term)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/terminal-light.webp"><img src="docs/screenshots/terminal.webp" width="100%" alt="O Terminal dividido em dois painéis: à esquerda, blocos de git status, de um build do cargo com um aviso e de um comando que falhou com a sugestão Did you mean cargo test; à direita, o htop no seu próprio painel"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Gerenciador de arquivos

Navegue em abas com painel de visualização, abra um .zip como pasta e copie milhares de arquivos pequenos cerca de sete vezes mais rápido que o motor do Explorer. Renomear, copiar ou mover não toma o lugar de outro arquivo sem perguntar. Ele também pode desenhar a sua área de trabalho. As pastas que você fixa ficam num grupo próprio na barra lateral.

[Números →](#números)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-light.webp"><img src="docs/screenshots/explorer.webp" width="100%" alt="O gerenciador de arquivos na pasta Imagens, com as unidades e o espaço livre à esquerda e a prévia da foto selecionada à direita"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Buscar e desfazer

A busca roda em segundo plano, aceita * e ? e procura nesta pasta, na unidade ou no PC inteiro. Ctrl+Z e Ctrl+Y desfazem e refazem renomear, mover, copiar e excluir para a Lixeira.

[Código →](plugins/rust-explorer)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-search-light.webp"><img src="docs/screenshots/explorer-search.webp" width="100%" alt="Resultados de busca no gerenciador de arquivos, com as opções This folder, Drive C: e This PC acima"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Cópias que você pausa

A cópia mostra o arquivo, a velocidade, o tempo restante e a fila, com Pausar e Cancelar. O que falhou fica na lista com o motivo, e Tentar novamente copia só o que não chegou.

[Código →](plugins/rust-explorer/src/fm/jobview.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-copy-light.webp"><img src="docs/screenshots/explorer-copy.webp" width="100%" alt="O gerenciador de arquivos copiando uma pasta: um painel embaixo com o arquivo atual, 315 de 684 arquivos, a velocidade, o tempo restante e os botões Pause e Cancel"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Configurações

Mude resolução, escala, brilho e HDR, troque o dispositivo de som e ajuste o volume de cada app, entre no Wi-Fi e pareie Bluetooth conferindo o código antes de conectar. Uma mudança de resolução ou de escala volta sozinha em 15 segundos se você não a mantiver. Muitas páginas voltam aos valores iniciais do Windows com um clique, e isso pode ser desfeito.

[Código →](plugins/rust-settings)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/settings-light.webp"><img src="docs/screenshots/settings.webp" width="100%" alt="A página Bluetooth das Configurações: seções à esquerda, abas Network e Bluetooth e cartões de fones, mouse e teclado pareados, dois deles com a carga"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Seus próprios atalhos

Mude, desligue ou restaure os atalhos do WinRust numa só página. Uma combinação de que o Windows precisa ou que outra ação já usa é recusada, com o motivo.

[Código →](common/src/keys.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/shortcuts-light.webp"><img src="docs/screenshots/shortcuts.webp" width="100%" alt="A página Shortcuts das Configurações: uma lista de ações, cada uma com sua combinação de teclas e um botão Change"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Papéis de parede animados

Um vídeo seu atrás dos ícones da área de trabalho, outro em cada tela. Ele para sob uma janela em tela cheia, na tela bloqueada e na economia de bateria. Com o Wallpaper Engine instalado, os papéis de parede dele também podem ser escolhidos aqui.

[Código →](plugins/rs-wallpaper)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/wallpapers-light.webp"><img src="docs/screenshots/wallpapers.webp" width="100%" alt="A página Personalization das Configurações: o papel de parede animado Northern lights over the bay na tela 1, com tamanho, volume e velocidade"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Segurança numa página

O que a Segurança do Windows informa, as verificações rápida, completa e de pasta do Defender, o histórico de ameaças e a restauração da quarentena. A página nunca desliga a proteção.

[Código →](plugins/rust-settings/src/security.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/security-light.webp"><img src="docs/screenshots/security.webp" width="100%" alt="A página Security das Configurações: Protected, antivírus, firewall e proteção em tempo real ligados e botões de verificação rápida, completa e de pasta"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Gerenciador de Tarefas

Veja os processos agrupados por app com CPU, memória, disco, rede e GPU, encerre uma árvore inteira e descubra qual app de inicialização atrasou o boot, e em quanto. Os programas com janela vêm primeiro, e a lista mantém a ordem enquanto o ponteiro está sobre ela. Ctrl+Shift+Esc abre. Uma regra de prioridade faz um programa abrir sempre na prioridade que você definiu.

[Código →](plugins/rtaskmgr-win32)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/taskmgr-light.webp"><img src="docs/screenshots/taskmgr.webp" width="100%" alt="A página Processos do Gerenciador de Tarefas: apps agrupados com uso de CPU, memória, disco, rede e GPU, e um aviso sobre um processo sem assinatura acima da lista"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Velocidade

Troque para Jogo ou Trabalho e os serviços em segundo plano que você não usa param, voltando quando você troca de volta. Cada ajuste é opcional e a desinstalação o desfaz.

[O que muda →](#o-que-muda-no-windows)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/taskmgr-speed-light.webp"><img src="docs/screenshots/taskmgr-speed.webp" width="100%" alt="A página Velocidade do Gerenciador de Tarefas: os perfis Normal, Game e Work, a barra de memória com o botão Clear cache e uma lista de ajustes, cada um com sua chave"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Ferramentas do Windows, refeitas

Bloco de Notas, Calculadora, Visualizador de Eventos, Gerenciador de Dispositivos, Editor do Registro e Gerenciamento de Disco, cada um opcional e abrindo no lugar do programa do Windows. Remova um e o programa do Windows volta.

[O que muda →](#o-que-muda-no-windows)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/events-light.webp"><img src="docs/screenshots/events.webp" width="100%" alt="O Visualizador de Eventos no log System: à esquerda os logs com a contagem de erros, no meio os eventos agrupados por dia com o erro do serviço Windows Search selecionado e, à direita, os detalhes dele"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Capturas e gravação

Aperte Win+Shift+S para recortar uma área, uma janela ou a tela inteira, ou Win+Shift+R para gravar em MP4, com o microfone se quiser. O seletor nunca aparece na gravação. Marque a área com caneta, caixas, setas e desfoque antes de capturar, fixe-a por cima das janelas ou copie o texto dela.

[Código →](plugins/topbar/src/snip.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/capture-light.webp"><img src="docs/screenshots/capture.webp" width="100%" alt="O seletor de captura sobre a área de trabalho escurecida: uma área selecionada com o tamanho, marcada com uma caixa vermelha, uma seta amarela, uma linha azul e um trecho desfocado, as opções Region, Window e Full screen no topo e Copy e Done ao lado da seleção"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Capturas do seu jeito

Escolha a tecla, a área de transferência, um arquivo ou os dois, a pasta, um modelo de nome e PNG, JPG ou WebP. Dá para enviar a um servidor seu; isso vem desligado.

[Código →](plugins/topbar/src/ui/settings_panel/shot_page.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/shot-settings-light.webp"><img src="docs/screenshots/shot-settings.webp" width="100%" alt="A página Screenshots das configurações da barra: a tecla de captura, o destino da imagem, a pasta e o modelo de nome"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### WinRust Disk

Veja o que ocupa um disco num mapa de retângulos, lido direto da tabela mestre de arquivos do NTFS em segundos, e apague o que não precisa. Pastas do sistema são recusadas.

[Código →](plugins/winrust-disk)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/disk-light.webp"><img src="docs/screenshots/disk.webp" width="100%" alt="O WinRust Disk mostrando a unidade C como um treemap de pastas coloridas por tipo, com os totais e as maiores pastas numa coluna à direita"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Gerenciamento de Disco

Discos e volumes desenhados em escala. Há redimensionar, novo volume, letra, rótulo e formatar; os volumes de onde o Windows roda ficam bloqueados, e excluir ou redimensionar pede que você digite a letra da unidade.

[Código →](plugins/rs-diskmgmt)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/diskmgmt-light.webp"><img src="docs/screenshots/diskmgmt.webp" width="100%" alt="O Gerenciamento de Disco com dois discos em escala: os volumes como barras coloridas, a lista de volumes com o espaço livre embaixo e, à direita, o volume Data (D:) selecionado com Extend, Resize, Change letter, Change label, Format e Delete volume"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Visualizador de fotos

Abra uma imagem em cerca de 47 milissegundos: ela é decodificada enquanto a janela ainda está sendo criada. Percorra a tira de miniaturas, veja os detalhes, defina como papel de parede.

[Código →](plugins/photoview)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/photos-light.webp"><img src="docs/screenshots/photos.webp" width="100%" alt="O visualizador de fotos com um papel de parede abstrato brilhante, a tira de miniaturas embaixo e o tamanho, as cores e um botão Set as wallpaper à direita"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Player de vídeo

Um player pequeno sobre os codecs do próprio Windows: prévias ao buscar, legendas, velocidade, a pasta como fila, mini player. HEVC e AV1 precisam das extensões da Store; um motor mpv opcional está nos planos.

[Código →](plugins/videoview)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/video-light.webp"><img src="docs/screenshots/video.webp" width="100%" alt="O player de vídeo em pausa: uma aurora boreal com uma legenda, a barra de progresso por capítulos e os botões embaixo, e à direita a fila com os cinco vídeos da pasta"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Um instalador que desfaz

Ligue os programas que quiser, com uma prévia ao vivo de cada um, em um de cinco idiomas. Remove all deixa o Windows como estava, com cada valor salvo restaurado. Update atualiza tudo o que está instalado ou só os módulos que você escolher.

[Instalação →](#instalação)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/installer-light.webp"><img src="docs/screenshots/installer.webp" width="100%" alt="O instalador com o grupo Windows tools à vista: rs-notepad, rs-calc, rs-regedit, rs-events, rs-devices e rs-diskmgmt com chaves, a prévia do Bloco de Notas à direita e os botões Remove all, Update e Install embaixo"></picture>
</td>
</tr>
</table>

**As ferramentas do Windows** (o grupo "Windows tools" do instalador, desligadas até você ligá-las):

- **Bloco de Notas** (rs-notepad): abas, localizar e substituir, ir para a linha, mantém a codificação em que o arquivo foi lido, abre um arquivo de 50 MB em meio segundo, guarda abas não salvas como rascunhos.
- **Calculadora** (rs-calc): padrão, científica, programador e conversor, com matemática decimal de 64 dígitos, então 0,1 + 0,2 é 0,3.
- **Visualizador de Eventos** (rs-events): todos os logs do Windows, filtros, detalhes de um evento; as primeiras linhas do System em alguns milissegundos.
- **Gerenciador de Dispositivos** (rs-devices): a árvore de dispositivos, propriedades, ativar, desativar, desinstalar e ações de driver; dispositivos de que o Windows precisa não podem ser desativados nem desinstalados.
- **Editor do Registro** (rs-regedit): editores para todos os tipos de valor, localizar, importar e exportar .reg; toda exclusão, renomeação e importação tem backup antes e pode ser restaurada pela página Backups. Sem direitos de administrador, altera só o HKEY_CURRENT_USER.
- **Gerenciamento de Disco** (rs-diskmgmt): discos e volumes como um mapa; redimensionar, novo volume, excluir, letra, rótulo, formatar. Os volumes de onde o Windows roda e as partições do sistema ficam bloqueados; excluir ou redimensionar pede que a letra da unidade seja digitada.

**Também na caixa:**

- **Busca em milissegundos**: Alt+Space busca em todas as unidades NTFS a partir da tabela mestre de arquivos, sempre atualizada pelo diário de alterações. Fixe um resultado pelo menu de clique direito e ele passa a vir primeiro; a página Search das Configurações lista as pastas a ignorar. `*.mp3` busca pela extensão, e Win+R abre um app pelo nome.
- **Notificações e calendário**: uma central de notificações acima do calendário para os avisos do próprio WinRust e os balões dos ícones da bandeja, com Não perturbe. Adicione um lembrete a qualquer dia do calendário e a barra avisa quando chegar a hora.
- **Na barra**: marcas sob os apps em execução, uma cor por app; selos que os programas põem nos ícones, a contagem de não lidas do Discord e um ponto quando um app pede atenção; a velocidade da rede e, se você ligar, a GPU ao lado da carga, cada uma com um cartão de detalhes.
- **Emoji e símbolos**: Win+. ou Win+; abre um seletor com tons de pele, símbolos, busca e escolhas recentes, e insere na janela em que você estava digitando, sem precisar do Explorer.
- **Janelas à mão**: Visão de tarefas com cada janela ao vivo, Alt+Tab, listas de atalhos e prévias nos botões da barra, Win+X, Win+1..9 e, sem o Explorer, Win+setas, Win+M e Win+Home. Ao arrastar uma janela para uma borda ou um canto da tela, aparece onde ela vai parar.
- **Atalhos nossos**: Win+T ou Ctrl+Alt+T abre o Terminal (assim como "Abrir no Terminal" no gerenciador de arquivos), Ctrl+Alt+W organiza as janelas abertas, ` no gerenciador de arquivos abre um terminal na pasta, e, sem o Explorer, três dedos no touchpad abrem a busca, mostram a área de trabalho ou trocam de janela.
- **O seu visual**: claro, escuro ou automático, cinco cores de destaque ou qualquer cor, a opacidade e o tamanho da barra, ocultar automaticamente, modelos que salvam um visual inteiro, animações completas, reduzidas ou desligadas, cinco idiomas trocados na hora e ícones próprios para cada programa e para as ferramentas do Windows na barra.
- **Atualizações assinadas**: uma tarefa agendada verifica as versões deste repositório, confere um manifesto assinado com ed25519 e o SHA-256 de cada arquivo, e nunca instala uma build mais antiga.
- **Um shell sem o Explorer**: o rs-shell mantém a sessão (área de trabalho, inicialização, login) e o reshell mantém Win+D, Win+E e Win+I funcionando e, se a barra cair, traz a barra de tarefas de volta e inicia a barra de novo.
- **Ferramentas de limpeza**: o rs-du limpa caches com quarentena de 30 dias; na linha de comando, o debloat desliga telemetria, Copilot, Recall e anúncios (reversível) e o purge remove os apps da Store que vêm com o Windows (irreversível, lista primeiro).

---

## Instalação

1. Baixe o `WinRust.exe` da [última versão](https://github.com/limeflash/winrust-re/releases/latest) (Windows 10 ou 11, x64) ou [compile você mesmo](#compilar).
2. Execute como administrador. O SmartScreen avisa sobre um exe sem assinatura: **Mais informações → Executar assim mesmo**.
3. A janela abre com os programas recomendados ligados: a barra, a busca, o Gerenciador de Tarefas, as Configurações, o Terminal, o WinRust Disk, o visualizador de fotos e o player de vídeo, com o Explorer mantido. Ligue o rust-explorer para torná-lo o shell, desligue o que não quiser e aperte **Install**. Os componentes entram na ordem certa; um que falhe não para os outros, e a última página lista o resultado de cada um. As ferramentas do Windows (Bloco de Notas, Calculadora e as outras) ficam em um grupo próprio e continuam desligadas até você ligá-las.

Se o UAC pedir a senha de outro administrador, as suas configurações ainda vão para o usuário conectado; se o instalador não souber quem é, ele para antes de mudar qualquer coisa.

**Atualizações.** Uma tarefa agendada `WinRust-update` procura uma nova versão na inicialização e uma vez por dia. Um programa em execução passa para a nova versão na próxima vez que abrir. Para desligar, execute `plugin-launcher autoupdate off` (`on` traz de volta; a escolha fica em `HKLM\...\Uninstall\WinRust\AutoUpdate` e sobrevive a uma reinstalação); para atualizar à mão, execute um `WinRust.exe` mais novo e aperte **Update**. Log: `%ProgramData%\plugin-launcher\install.log`.

**Remover.** **Remove all** no instalador, ou **Configurações → Aplicativos → Aplicativos instalados → WinRust → Desinstalar**, traz de volta a Pesquisa do Windows, a barra de tarefas, o Explorer e os serviços. Um componente: `plugin-launcher uninstall <nome>`. Ficou sem barra de tarefas ou área de trabalho? Ctrl+Alt+Del → Gerenciador de Tarefas → Executar nova tarefa → `explorer.exe`, depois rode o instalador e aperte Remove all.

### O que muda no Windows

| Componente | Mudanças |
|---|---|
| rust-search | Desliga o serviço Windows Search, bloqueia o SearchHost.exe, esconde a caixa de pesquisa da barra de tarefas |
| rtaskmgr | `taskmgr.exe` é redirecionado para ele (o arquivo do sistema fica intacto); instala o rs-du; as chaves da página Velocidade são opcionais e desfeitas na desinstalação |
| topbar | Esconde a barra de tarefas padrão; instala reshell, rs-du e um bloco opcional no perfil do PowerShell (`zoxide`, `rg`, `eza`, `bat`, inativo se faltarem) |
| rust-explorer | As pastas abrem nele; o Explorer deixa de ser o shell (e volta se a barra falhar); em instalações novas ajusta InventorySvc, DoSvc e o limite de divisão do svchost quando seus valores podem ser salvos. Requer o topbar |
| Configurações, Terminal, Disk, visualizador de fotos, player de vídeo | Só os próprios arquivos e um atalho no Iniciar, e para o visualizador e o player uma entrada em "Abrir com"; enquanto há um papel de parede animado escolhido, o player dele inicia no login |
| Ferramentas do Windows: Bloco de Notas, Calculadora, Editor do Registro, Visualizador de Eventos, Gerenciador de Dispositivos, Gerenciamento de Disco (opcionais) | Cada uma numa pasta própria com um atalho no Iniciar. `notepad.exe`, `calc.exe`, `regedit.exe` e `eventvwr.exe` são redirecionados para elas (os arquivos do sistema ficam intactos), e o Visualizador de Eventos, o Gerenciador de Dispositivos e o Gerenciamento de Disco também abrem pelos seus `.msc`: enquanto um deles estiver instalado, um pequeno rs-mmc faz as vezes do `mmc.exe` e entrega todo outro console ao real. O redirecionamento só é gravado depois que o novo exe iniciou uma vez, e a desinstalação devolve o valor anterior |
| debloat (linha de comando) | Serviços e políticas; valores antigos salvos e restaurados na desinstalação |
| purge (linha de comando) | **Irreversível.** Remove os apps que vêm com o Windows de todos os usuários e da imagem; `purge.exe` sozinho só lista |

Os valores originais ficam em `HKLM\SOFTWARE\plugin-launcher\<componente>`; arquivos do sistema são contornados, nunca apagados.

---

## Como é feito

1. **Uma camada de desenho para todos os programas.** `ui/` (`winrust-ui`) é nossa: Direct2D e DirectWrite, DirectComposition para a barra e seus painéis, uma moldura de janela com layouts de Snap e widgets cuja lógica é testada sem janela.
2. **Imagens que dá para testar.** Toda janela se desenha num PNG sem janela (`--render`), passa por todos os estados nos dois temas (`--render-all`), confere a si mesma com o caminho real (`--selftest`) e mede seus quadros (`--bench`).
3. **Um shell sem o Explorer.** Com o rust-explorer como shell, o `rs-shell` mantém a sessão. Páginas do Windows que só abrem com o Explorer recebem o Explorer emprestado enquanto ficam abertas, com os seus direitos normais.
4. **Direitos normais para o que você abre.** A barra pode rodar elevada; o que ela abre recebe o token da própria sessão, então seus apps nunca herdam direitos de administrador.
5. **Eventos, não sondagem.** A barra segue os eventos das janelas em vez de listá-las num timer, as mudanças nas pastas chegam por notificação e nada é desenhado enquanto nada muda.
6. **Tudo pode ser desfeito.** Cada valor original é salvo antes da mudança e restaurado na desinstalação; se a barra cair, o reshell traz a barra de tarefas de volta.

```mermaid
flowchart LR
  installer["WinRust.exe<br/>instalador · atualizações · desfazer"]
  subgraph shell["O shell"]
    bar["topbar<br/>barra · Iniciar · painéis"]
    rsshell["rs-shell<br/>mantém a sessão"]
    reshell["reshell<br/>atalhos · vigia"]
    explorer["rust-explorer<br/>arquivos · área de trabalho"]
  end
  subgraph apps["Apps"]
    term["rs-term<br/>Terminal"]
    settings["rust-settings"]
    taskmgr["rtaskmgr"]
    search["rust-search"]
    disk["WinRust Disk"]
    photos["Visualizador de fotos"]
    video["Player de vídeo"]
    tools["Ferramentas do Windows<br/>Bloco de Notas · Calculadora · Eventos<br/>Dispositivos · Registro · Disco"]
  end
  ui[("winrust-ui<br/>Direct2D · DirectComposition · widgets")]
  installer -- "instala, salva os originais" --> shell
  installer --> apps
  reshell -- "traz a barra de tarefas de volta" --> bar
  rsshell -- "mantém a área de trabalho, empresta o Explorer" --> explorer
  shell --> ui
  apps --> ui
```

## Números

Uma máquina (Windows 11, notebook Ryzen, SSD NTFS); ordens de grandeza, não resultados de laboratório.

| O quê | Windows | WinRust:RE | |
|---|---|---|---|
| Achar um arquivo em todo o C: (rust-search vs `dir /s` em uma pasta) | 8.340 ms | 45 ms | **185× mais rápido** |
| Copiar 5.000 arquivos pequenos, ~160 MB (copiador próprio vs IFileOperation) | 16,3 s | 2,3 s | **7× mais rápido** |
| Compactar os mesmos arquivos em ZIP (vs `Compress-Archive`) | 48,4 s | 0,75 s | **64× mais rápido** |
| Copiar um arquivo de 1 GB | 0,58 s | 0,60 s | igual |
| Exe do gerenciador de arquivos | 3.280 KB (explorer.exe) | 2.512 KB | 23% menor |
| Exe do Gerenciador de Tarefas | 5.791 KB (Taskmgr.exe) | 2.020 KB | 65% menor |

A busca lê um índice MFT pronto (cerca de 50 MB de memória), enquanto o `dir` percorre o disco. Os números de cópia e ZIP vêm de `cargo test -p rust-explorer --release bench -- --ignored`.

---

## Para desenvolvedores

```
src/          o instalador (plugin-launcher.exe, publicado como WinRust.exe): tabela PLUGINS, install/, update/, ui/
common/       winrust-common: idiomas (t!/tf!), estilos e paletas, registro, processos, leitor de MFT
ui/           winrust-ui: host de janela, renderizador Direct2D/DirectComposition, widgets, --render/--selftest/--bench
plugins/      um crate por programa: topbar, rust-explorer, rs-shell, rust-settings, rs-wallpaper, rtaskmgr-win32, winrust-disk, photoview,
              videoview, rust-term, rust-search (workspace próprio), rs-du, debloat, purge,
              rs-notepad, rs-calc, rs-events, rs-devices, rs-regedit, rs-diskmgmt, rs-mmc (as ferramentas do Windows)
ReShell/      reshell: atalhos da área de trabalho e o vigia da barra
scripts/      build, atualizar um plugin, release, os ícones, as imagens do README
```

### Compilar

Windows x64, Rust 1.100+ com o toolchain MSVC.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1   # plugins -> payload\ -> target\release\plugin-launcher.exe
cargo test --workspace --release                                   # e: cd plugins\rust-search; cargo test --release
```

`build-plugins.ps1` compila só os plugins, `update-plugin.ps1 <plugin>` recompila e reinstala um, `user-mode.ps1` roda as partes do shell sobre o Explorer sem administrador, `readme-shots.py` desenha as imagens desta página.

### Ver uma janela sem executá-la

```powershell
target\release\topbar.exe --render-panel out.png start state=picker scale=1.5
target\release\rs-term.exe --render out.png state=blocks light
target\release\rtaskmgr-win32.exe --render-all shots\        # todos os estados, escuro e claro, 1x e 1.5x
```

### Linha de comando (administrador)

```
plugin-launcher list
plugin-launcher install <plugin>... --yes     (ou `all`; sem --yes só mostra os avisos)
plugin-launcher install <plugin>... --dry-run --json   (o JSON do que o install faria, em ordem; não muda nada; os dois sinalizadores são obrigatórios)
plugin-launcher uninstall <plugin>
plugin-launcher rollback --yes                (remover tudo)
plugin-launcher autoupdate                    (uma verificação de atualização agora)
plugin-launcher autoupdate now                (verifica mesmo com a atualização automática desligada; pergunta antes de instalar)
plugin-launcher autoupdate on|off            (a chave da atualização automática)
```

Para adicionar um plugin: um crate em `plugins/`, uma linha em `payload.txt`, um par install/uninstall em `src/install/` que salve os originais primeiro e uma entrada em `PLUGINS`.

---

## WinRust:RE e WinRust

O WinRust:RE começou em novembro de 2026 como um fork do [WinRust](https://github.com/HuhDept/WinRust). Hoje é um projeto próprio.

| | |
|---|---|
| **Código** | Cerca de 280.000 linhas de Rust. O fork começou com 45.000, e mais da metade delas já não existe. |
| **Design** | Um visual próprio, igual em todas as janelas, sobre uma camada de desenho nossa. |
| **Decisões** | Planos, estrutura do código, versões e numeração próprios. |
| **Licença e regras** | [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE), como consta neste repositório. Se o WinRust mudar a licença, os avisos ou as regras dele, os nossos continuam iguais. |

Quando uma ideia ou correção de lá nos serve, nós a pegamos e anotamos isso no código. Bugs e ideias sobre o WinRust:RE vão para as [nossas issues](https://github.com/limeflash/winrust-re/issues).

## Créditos

O WinRust:RE nasceu do [WinRust](https://github.com/HuhDept/WinRust), de Lemxy e HuhDept. A base do instalador, o rust-search, o copiador de arquivos e boa parte do trabalho inicial de sistema vêm desse projeto e dos seus [colaboradores](CONTRIBUTORS.md). Obrigado!

## Licença

[MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE), à sua escolha.
