<h1 align="center">
  <img src="assets/icons/svg/app.svg" alt="Логотип WinRust:RE" width="72" valign="middle"> WinRust:RE
</h1>

<p align="center">
  <img alt="Windows 10 и 11, x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-14b8a6?style=flat-square&logo=windows&logoColor=white&labelColor=0f172a">
  <img alt="Написано на Rust, редакция 2024" src="https://img.shields.io/badge/Rust-2024%20edition-14b8a6?style=flat-square&logo=rust&logoColor=white&labelColor=0f172a">
  <img alt="Лицензия MIT или Apache-2.0" src="https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-14b8a6?style=flat-square&labelColor=0f172a">
  <a href="https://github.com/limeflash/winrust-re/releases/latest"><img alt="Последний релиз" src="https://img.shields.io/github/v/release/limeflash/winrust-re?style=flat-square&label=release&color=14b8a6&labelColor=0f172a"></a>
  <a href="https://github.com/limeflash/winrust-re/releases"><img alt="Скачивания всех релизов" src="https://img.shields.io/github/downloads/limeflash/winrust-re/total?style=flat-square&color=14b8a6&labelColor=0f172a"></a>
  <a href="https://github.com/limeflash/winrust-re/stargazers"><img alt="Звёзды на GitHub" src="https://img.shields.io/github/stars/limeflash/winrust-re?style=flat-square&color=14b8a6&labelColor=0f172a"></a>
</p>

<p align="center">
  <sub><a href="README.md">English</a> · Русский · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a></sub>
</p>

<h2 align="center">Рабочий стол Windows, заново собранный на Rust.</h2>

<p align="center">
  Панель задач, «Пуск», Проводник, Параметры, Диспетчер задач и поиск Windows — заново, в виде маленьких нативных программ, которые рисует видеокарта, и в придачу свой терминал и шесть необязательных программ Windows. Никакого .NET и WebView: любое окно открывается за десятки миллисекунд, у всех один дизайн, светлый или тёмный, а всё, что изменил установщик, возвращается одной кнопкой.
</p>

<h3 align="center"><a href="https://github.com/limeflash/winrust-re/releases/latest"><ins>Скачать WinRust:RE</ins></a> &nbsp;·&nbsp; <a href="#установка"><ins>Установка</ins></a> &nbsp;·&nbsp; <a href="#возможности"><ins>Обзор →</ins></a></h3>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/hero-light.webp">
    <img src="docs/screenshots/hero.webp" width="960" alt="«Пуск» WinRust:RE на весь экран: сверху три рабочих стола, под ними поле поиска, вкладки приложений, сетка приложений с папками, недавние файлы и панель внизу">
  </picture>
</p>

<p align="center"><sub>Все картинки на этой странице нарисованы самими программами, без окна, по их демо-данным (<a href="scripts/readme-shots.py">scripts/readme-shots.py</a>), и подстраиваются под тему GitHub.</sub></p>

<p align="center">Начинался как форк WinRust, сегодня это самостоятельный проект. <a href="#winrustre-и-winrust">Как они связаны →</a></p>

> [!WARNING]
> WinRust:RE отключает поиск Windows, прячет панель задач и может заменить Проводник в роли оболочки. Exe не подписан, поэтому SmartScreen будет предупреждать. Перед установкой создаётся точка восстановления, если включена защита системы, а при удалении всё откатывается, но сначала попробуйте на запасном компьютере или в виртуальной машине.
>
> **Скачивайте только из [GitHub Releases](https://github.com/limeflash/winrust-re/releases).** Сайта у WinRust:RE нет: `winrust.com` не наш.

## Возможности

<table>
<tr>
<td width="50%" valign="middle">

### «Пуск» на весь экран

Нажмите Win — и «Пуск» займёт экран: сверху ваши рабочие столы, поиск по приложениям, файлам и параметрам, вкладки приложений, которые вы собираете сами. Бросьте одно приложение на другое — получится папка.

[Код →](plugins/topbar/src/ui/start_panel.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/start-light.webp"><img src="docs/screenshots/start.webp" width="100%" alt="«Пуск», где выбираются приложения для вкладки Craft: сетка плиток, восемь из них отмечены, сверху поле поиска и кнопка Done"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Или компактный «Пуск»

Те же приложения, вкладки и поиск в карточке над панелью, включается одним переключателем в настройках панели. В списке всех приложений можно оставить папки из «Пуска» Windows, в обоих размерах.

[Код →](plugins/topbar/src/ui/start_panel/compact.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/start-compact-light.webp"><img src="docs/screenshots/start-compact.webp" width="100%" alt="Компактный «Пуск» карточкой над панелью: поле поиска, вкладки, сетка приложений с папками, недавние файлы и учётная запись"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Панель под себя

Классическая, плавающая или док; снизу, слева или справа, на каждом мониторе; закреплённые кнопки переставляются перетаскиванием. Над видео на весь экран задержите указатель у края — и панель выедет. Необязательный Dynamic Island показывает, что играет, часы и ближайшее напоминание, а рядом с развёрнутым окном сворачивается в тонкую линию. Приложения, которым не хватает места, получают значки поменьше, а потом уходят под «+N»; файлы, брошенные на кнопку приложения, открываются в нём. Окна, прижатые друг к другу, возвращаются вместе из миниатюр приложения, а меню панели по правой кнопке можно собрать самому. Настройки панели сразу показывают, что меняет переключатель, находят любую настройку по названию и возвращают страницу к начальным значениям, а это можно отменить.

[Код →](plugins/topbar)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/bar-light.webp"><img src="docs/screenshots/bar.webp" width="100%" alt="Настройки панели на странице What to show: слева разделы со значками, сверху вкладки, живая полоска панели, где значки включаются щелчком, и переключатели поиска, представления задач и нагрузки компьютера"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Стеклянная панель

Включите, и сквозь панель будет виден размытый рабочий стол: три плотности, четыре размера значков дока, значки приподнимаются под указателем, при желании поле поиска. Сплошной она становится в удалённом сеансе, при выключенной прозрачности Windows и, если хотите, от батареи.

[Код →](plugins/topbar/src/glass.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/glass-light.webp"><img src="docs/screenshots/glass.webp" width="100%" alt="Страница «Стекло» в настройках панели над стеклянным доком на обоях с морем: живая картинка дока, переключатель стекла, плотность, оттенок, светящийся край и отключение размытия от батареи"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Быстрые настройки

Wi-Fi, Bluetooth, ночной свет, звук, то, что сейчас играет, и батарея — в одном клике на панели. Перетащите плитку туда, где ей удобнее, и панель запомнит порядок. У Bluetooth своя страница с зарядом каждого устройства; VPN, сила ночного света и микшер громкости тоже здесь.

[Код →](plugins/topbar/src/ui/quick_popup.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/quick-light.webp"><img src="docs/screenshots/quick.webp" width="100%" alt="Быстрые настройки над правым краем панели: плитку Dark style подняли и несут ко второму месту, остальные плитки притушены"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Календари рядом с часами

Вставьте iCal-адрес календаря Google, iCloud или Outlook либо любой подписки .ics, и события дня встанут рядом с напоминаниями. Только чтение; адреса хранятся на компьютере зашифрованными.

[Код →](plugins/topbar/src/calendars.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/calendar-light.webp"><img src="docs/screenshots/calendar.webp" width="100%" alt="Панель календаря над часами: месяц с отметками на днях, события дня из рабочего и семейного календарей и поле для напоминания"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Журнал буфера обмена

Когда Проводник не оболочка, Win+V открывает до 25 текстов, ссылок, кусков кода и картинок. Нужное можно закрепить, вставить одним кликом. Всё живёт в памяти, а копии, которые программа пометила как личные, пропускаются.

[Код →](plugins/topbar/src/ui/clip_panel.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/clipboard-light.webp"><img src="docs/screenshots/clipboard.webp" width="100%" alt="Карточка буфера обмена с тремя записями: ссылка, картинка 1920 на 1080 и заметка, и кнопка Clear all"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Терминал из блоков

Каждая команда возвращается блоком: папка, ветка, код выхода и подсказка «Did you mean». Делите окно на панели, ищите по выводу, а любое действие найдётся в палитре команд (Ctrl+Shift+P).

[Код →](plugins/rust-term)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/terminal-light.webp"><img src="docs/screenshots/terminal.webp" width="100%" alt="Терминал, разделённый на две панели: слева блоки git status, сборки cargo с одним предупреждением и неудачной команды с подсказкой Did you mean cargo test, справа htop в своей панели"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Файловый менеджер

Вкладки и панель предпросмотра, .zip открывается как папка, а тысячи мелких файлов копируются примерно в семь раз быстрее, чем движком Проводника. Переименование, копирование и перемещение не занимают место другого файла без спроса. Умеет рисовать и рабочий стол. Закреплённые вами папки стоят слева отдельной группой.

[Цифры →](#цифры)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-light.webp"><img src="docs/screenshots/explorer.webp" width="100%" alt="Файловый менеджер в папке «Изображения»: слева диски со свободным местом, справа предпросмотр выбранной фотографии"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Поиск и отмена

Поиск идёт в фоне, понимает * и ? и ищет в этой папке, на её диске или на всём компьютере. Ctrl+Z и Ctrl+Y отменяют и повторяют переименование, перемещение, копирование и удаление в корзину.

[Код →](plugins/rust-explorer)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-search-light.webp"><img src="docs/screenshots/explorer-search.webp" width="100%" alt="Результаты поиска в файловом менеджере, над ними кнопки This folder, Drive C: и This PC"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Копирование с паузой

Видно файл, скорость, сколько осталось и очередь, есть «Пауза» и «Отмена». Что не скопировалось, остаётся в списке с причиной, а «Повторить» докопирует только это.

[Код →](plugins/rust-explorer/src/fm/jobview.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/explorer-copy-light.webp"><img src="docs/screenshots/explorer-copy.webp" width="100%" alt="Файловый менеджер копирует папку: внизу панель с текущим файлом, 315 из 684 файлов, скоростью, оставшимся временем и кнопками Pause и Cancel"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Параметры

Разрешение, масштаб, яркость и HDR, выбор звукового устройства и громкость каждой программы, Wi-Fi и сопряжение Bluetooth, где код сверяется до подключения. Новое разрешение или масштаб сами откатятся через 15 секунд, если вы их не подтвердите. Многие страницы одним нажатием возвращаются к начальным значениям Windows, и это можно отменить.

[Код →](plugins/rust-settings)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/settings-light.webp"><img src="docs/screenshots/settings.webp" width="100%" alt="Страница Bluetooth в Параметрах: слева разделы, сверху вкладки Network и Bluetooth, ниже карточки наушников, мыши и клавиатуры, у двух виден заряд"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Свои сочетания клавиш

Сочетания WinRust можно сменить, выключить или вернуть на одной странице. То, что нужно Windows или занято другим действием, не примется, и будет написано почему.

[Код →](common/src/keys.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/shortcuts-light.webp"><img src="docs/screenshots/shortcuts.webp" width="100%" alt="Страница Shortcuts в Параметрах: список действий, у каждого сочетание клавиш и кнопка Change"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Живые обои

Своё видео под значками рабочего стола, на каждом мониторе своё. Под полноэкранным окном, на заблокированном экране и при экономии заряда оно стоит. Если установлена Wallpaper Engine, её обои тоже можно выбрать здесь.

[Код →](plugins/rs-wallpaper)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/wallpapers-light.webp"><img src="docs/screenshots/wallpapers.webp" width="100%" alt="Страница Personalization в Параметрах: живые обои Northern lights over the bay играют на первом дисплее, ниже размер, громкость и скорость"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Безопасность на одной странице

Что сообщает Безопасность Windows, быстрая, полная и выборочная проверки Defender, история угроз и восстановление из карантина. Защиту страница не выключает.

[Код →](plugins/rust-settings/src/security.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/security-light.webp"><img src="docs/screenshots/security.webp" width="100%" alt="Страница Security в Параметрах: Protected, антивирус, брандмауэр и защита в реальном времени включены, кнопки быстрой, полной и выборочной проверки"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Диспетчер задач

Процессы, сгруппированные по приложениям, с ЦП, памятью, диском, сетью и GPU, завершение целого дерева и ответ на вопрос, какая программа автозапуска и насколько замедлила загрузку. Программы с окнами идут первыми, а пока указатель над списком, его порядок не меняется. Открывается по Ctrl+Shift+Esc. Правило приоритета запускает программу с заданным вами приоритетом каждый раз.

[Код →](plugins/rtaskmgr-win32)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/taskmgr-light.webp"><img src="docs/screenshots/taskmgr.webp" width="100%" alt="Страница «Процессы» Диспетчера задач: приложения с их нагрузкой на ЦП, память, диск, сеть и GPU, над списком предупреждение о неподписанном процессе"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Скорость

Включите профиль «Игра» или «Работа» — лишние фоновые службы остановятся, а при возврате запустятся снова. Каждая настройка включается только вами и откатывается при удалении.

[Что меняется →](#что-меняется-в-windows)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/taskmgr-speed-light.webp"><img src="docs/screenshots/taskmgr-speed.webp" width="100%" alt="Страница «Скорость» Диспетчера задач: профили Normal, Game и Work, полоса памяти с кнопкой Clear cache и список настроек, у каждой свой переключатель"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Программы Windows, заново

Блокнот, Калькулятор, Просмотр событий, Диспетчер устройств, Редактор реестра и Управление дисками: каждая необязательна и открывается вместо программы Windows. Удалите одну, и программа Windows вернётся.

[Что меняется →](#что-меняется-в-windows)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/events-light.webp"><img src="docs/screenshots/events.webp" width="100%" alt="Просмотр событий на журнале System: слева журналы со счётчиками ошибок, посередине события по дням с выбранной ошибкой службы Windows Search, справа её подробности"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Снимки и запись экрана

Win+Shift+S — снимок области, окна или всего экрана, Win+Shift+R — запись в MP4, при желании с микрофоном. Сама рамка выбора в запись никогда не попадает. Область можно разметить до снимка пером, рамкой, стрелкой и размытием, закрепить поверх окон или скопировать из неё текст.

[Код →](plugins/topbar/src/snip.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/capture-light.webp"><img src="docs/screenshots/capture.webp" width="100%" alt="Выбор области для снимка над притушенным рабочим столом: выделенная область с размером и пометками: красная рамка, жёлтая стрелка, синяя линия и размытое место, сверху варианты Region, Window и Full screen, рядом кнопки Copy и Done"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Снимки по-своему

Выберите клавишу, буфер обмена, файл или оба, папку, шаблон имени и PNG, JPG или WebP. Отправку на свой сервер можно настроить, по умолчанию она выключена.

[Код →](plugins/topbar/src/ui/settings_panel/shot_page.rs)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/shot-settings-light.webp"><img src="docs/screenshots/shot-settings.webp" width="100%" alt="Страница Screenshots в настройках панели: клавиша снимка, куда уходит картинка, папка и шаблон имени"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### WinRust Disk

Увидьте, чем занят диск, на карте из прямоугольников: она читается прямо из главной таблицы NTFS за секунды. Ненужное можно удалить, системные папки программа не тронет.

[Код →](plugins/winrust-disk)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/disk-light.webp"><img src="docs/screenshots/disk.webp" width="100%" alt="WinRust Disk показывает диск C в виде карты папок, раскрашенных по типу, справа итоги диска и самые большие папки"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Управление дисками

Диски и тома в масштабе. Есть изменение размера, новый том, буква, метка и форматирование; тома, с которых работает Windows, заблокированы, а удаление и изменение размера просят набрать букву диска.

[Код →](plugins/rs-diskmgmt)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/diskmgmt-light.webp"><img src="docs/screenshots/diskmgmt.webp" width="100%" alt="Управление дисками: два диска в масштабе, тома цветными полосами, под ними список томов со свободным местом, справа выбранный том Data (D:) с кнопками Extend, Resize, Change letter, Change label, Format и Delete volume"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Просмотр фото

Картинка открывается примерно за 47 миллисекунд: она декодируется, пока окно ещё создаётся. Лента миниатюр, сведения о файле и «Сделать обоями».

[Код →](plugins/photoview)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/photos-light.webp"><img src="docs/screenshots/photos.webp" width="100%" alt="Просмотр фото с яркими абстрактными обоями, под ними лента миниатюр, справа размер, цвета и кнопка Set as wallpaper"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Видеоплеер

Небольшой плеер на кодеках самой Windows: превью при перемотке, субтитры, скорость, очередь из папки, мини-плеер. Для HEVC и AV1 нужны расширения из Store; необязательный движок mpv в планах.

[Код →](plugins/videoview)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/video-light.webp"><img src="docs/screenshots/video.webp" width="100%" alt="Видеоплеер на паузе: северное сияние с субтитром, под ним полоса перемотки по главам и кнопки, справа очередь из пяти видео папки"></picture>
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Установщик с откатом

Включите нужные программы — у каждой живой предпросмотр, — на одном из пяти языков. «Удалить всё» возвращает Windows как было, со всеми сохранёнными значениями. Update обновляет всё установленное или только выбранные модули.

[Установка →](#установка)

</td>
<td width="50%">
<picture><source media="(prefers-color-scheme: light)" srcset="docs/screenshots/installer-light.webp"><img src="docs/screenshots/installer.webp" width="100%" alt="Установщик с группой Windows tools: rs-notepad, rs-calc, rs-regedit, rs-events, rs-devices и rs-diskmgmt с переключателями, справа предпросмотр Блокнота, внизу кнопки Remove all, Update и Install"></picture>
</td>
</tr>
</table>

**Программы Windows** (группа «Windows tools» в установщике, выключены, пока вы их не включите):

- **Блокнот** (rs-notepad): вкладки, поиск и замена, переход к строке, сохраняет ту кодировку, в которой прочитал файл, открывает файл на 50 МБ за полсекунды, держит несохранённые вкладки как черновики.
- **Калькулятор** (rs-calc): обычный, инженерный, программиста и конвертер, десятичная арифметика в 64 знака, так что 0,1 + 0,2 равно 0,3.
- **Просмотр событий** (rs-events): все журналы Windows, фильтры, подробности события; первые строки журнала System за несколько миллисекунд.
- **Диспетчер устройств** (rs-devices): дерево устройств, свойства, включение, отключение, удаление и действия с драйверами; устройства, которые нужны Windows, отключить или удалить нельзя.
- **Редактор реестра** (rs-regedit): редакторы для каждого типа значений, поиск, импорт и экспорт .reg; каждое удаление, переименование и импорт сначала сохраняется в резервную копию, её можно вернуть на странице Backups. Без прав администратора меняет только HKEY_CURRENT_USER.
- **Управление дисками** (rs-diskmgmt): диски и тома в виде карты; изменение размера, новый том, удаление, буква, метка, форматирование. Тома, с которых работает Windows, и системные разделы заблокированы; удаление и изменение размера просят набрать букву диска.

**Ещё в комплекте:**

- **Поиск за миллисекунды**: Alt+Space ищет по всем дискам NTFS прямо в главной таблице файлов, а журнал изменений держит индекс свежим. Закрепите результат в его контекстном меню, и он окажется первым; на странице Search в Параметрах задаются папки, которые поиск пропускает. Из равных совпадений выше то, что вы открываете из поиска чаще. `*.mp3` ищет по расширению, а Win+R запускает приложение по имени. `text:фраза *.rs C:\папка` ищет внутри файлов (обычный текст, PDF и документы Office; расширения и папка не обязательны): фоновой индексации нет, поэтому первый поиск читает файлы и может идти долго.
- **Уведомления и календарь**: центр уведомлений над календарём для уведомлений самого WinRust и всплывающих сообщений значков в трее, с режимом «Не беспокоить». Добавьте напоминание на любой день календаря, и панель скажет, когда оно наступит.
- **На панели**: отметки под запущенными приложениями, свой цвет у каждого; значки, которые программы ставят на свою иконку, число непрочитанного в Discord и точка, когда приложение просит внимания; скорость сети и, если включить, GPU рядом с нагрузкой, у каждого карточка подробностей.
- **Эмодзи и символы**: Win+. или Win+; открывает выбор с оттенками кожи, символами, поиском и недавними, а вставляет в окно, где вы печатали, без Проводника.
- **Окна под рукой**: «Представление задач», где каждое окно — живая картинка, Alt+Tab, списки переходов и превью на кнопках панели, Win+X, Win+1..9, а без Проводника Win+стрелки, Win+M и Win+Home. Когда окно тащат к краю или углу экрана, видно, куда оно встанет.
- **Свои сочетания**: Win+T или Ctrl+Alt+T открывает Терминал (как и «Открыть в Терминале» в файловом менеджере), Ctrl+Alt+W раскладывает открытые окна, ` в файловом менеджере открывает терминал в этой папке, а без Проводника три пальца на тачпаде открывают поиск, показывают рабочий стол или переключают окна.
- **Свой вид**: светлая, тёмная или авто тема, пять акцентов или любой цвет, прозрачность и размер панели, автоскрытие, шаблоны, которые сохраняют весь вид, анимации полные, умеренные или выключенные, пять языков с переключением на лету и свои значки у всех программ и у средств Windows на панели.
- **Подписанные обновления**: задача планировщика проверяет релизы этого репозитория, сверяет манифест с подписью ed25519 и SHA-256 каждого файла и никогда не ставит сборку старее установленной.
- **Оболочка без Проводника**: rs-shell держит сеанс (рабочий стол, автозапуск, вход), а reshell сохраняет Win+D, Win+E и Win+I а если панель упадёт, возвращает панель задач и запускает панель снова.
- **Уборка**: rs-du чистит кэши с 30-дневным карантином; из командной строки debloat выключает телеметрию, Copilot, Recall и рекламу (обратимо), а purge удаляет встроенные приложения Store (необратимо, сначала показывает список).

---

## Установка

1. Скачайте `WinRust.exe` из [последнего релиза](https://github.com/limeflash/winrust-re/releases/latest) (Windows 10 или 11, x64) или [соберите сами](#сборка).
2. Запустите от имени администратора. SmartScreen предупредит о неподписанном exe: **Подробнее → Выполнить в любом случае**.
3. Окно откроется с уже включёнными рекомендуемыми программами: панель, поиск, Диспетчер задач, Параметры, Терминал, WinRust Disk, просмотр фото и видеоплеер; Проводник остаётся на месте. Включите rust-explorer, если хотите сделать его оболочкой, выключите лишнее и нажмите **Install**. Компоненты ставятся в правильном порядке; если один не встал, остальные всё равно ставятся, а последняя страница показывает результат по каждому. Программы Windows (Блокнот, Калькулятор и остальные) лежат в отдельной группе и остаются выключенными, пока вы их не включите.

Если UAC спросит пароль другого администратора, ваши настройки всё равно уйдут тому, кто вошёл в систему; если установщик не может понять, кто это, он останавливается, ничего не изменив.

**Обновления.** Задача планировщика `WinRust-update` проверяет новый релиз при загрузке и раз в день. Работающая программа переходит на новую версию при следующем запуске. Чтобы выключить, выполните `plugin-launcher autoupdate off` (`on` возвращает; выбор хранится в `HKLM\...\Uninstall\WinRust\AutoUpdate` и переживает переустановку); чтобы обновить вручную, запустите более новый `WinRust.exe` и нажмите **Update**. Журнал: `%ProgramData%\plugin-launcher\install.log`.

**Удаление.** **«Удалить всё»** в установщике или **Параметры → Приложения → Установленные приложения → WinRust → Удалить** возвращают поиск Windows, панель задач, Проводник и службы. Один компонент: `plugin-launcher uninstall <имя>`. Остались без панели задач или рабочего стола? Ctrl+Alt+Del → Диспетчер задач → Запустить новую задачу → `explorer.exe`, затем запустите установщик и нажмите «Удалить всё».

### Что меняется в Windows

| Компонент | Изменения |
|---|---|
| rust-search | Отключает службу Windows Search, блокирует SearchHost.exe, прячет поле поиска на панели задач |
| rtaskmgr | `taskmgr.exe` перенаправляется на него (системный файл не трогается); ставит rs-du; переключатели страницы «Скорость» включаются только вручную и откатываются при удалении |
| topbar | Прячет стандартную панель задач; ставит reshell, rs-du и необязательный блок в профиль PowerShell (`zoxide`, `rg`, `eza`, `bat`; ничего не делает, если их нет) |
| rust-explorer | Папки открываются в нём; Проводник перестаёт быть оболочкой (и возвращается, если панель упала); при новой установке подстраивает InventorySvc, DoSvc и порог разделения svchost, если их значения удаётся сохранить. Требует topbar |
| Параметры, Терминал, Disk, просмотр фото, видеоплеер | Только свои файлы и ярлык в «Пуске», у просмотрщика и плеера ещё пункт в «Открыть с помощью»; пока выбраны живые обои, их проигрыватель запускается при входе |
| Программы Windows: Блокнот, Калькулятор, Редактор реестра, Просмотр событий, Диспетчер устройств, Управление дисками (необязательно) | Каждая в своей папке с ярлыком в «Пуске». `notepad.exe`, `calc.exe`, `regedit.exe` и `eventvwr.exe` перенаправляются на них (системные файлы не трогаются), а Просмотр событий, Диспетчер устройств и Управление дисками открываются и из своих `.msc`: пока установлена хотя бы одна из них, вместо `mmc.exe` запускается маленький rs-mmc и передаёт все остальные консоли настоящему. Перенаправление записывается только после того, как новый exe один раз запустился, а при удалении прежнее значение возвращается |
| debloat (командная строка) | Службы и политики; старые значения сохраняются и возвращаются при удалении |
| purge (командная строка) | **Необратимо.** Удаляет встроенные приложения у всех пользователей и из образа; `purge.exe` без ключей только показывает список |

Исходные значения хранятся в `HKLM\SOFTWARE\plugin-launcher\<компонент>`; системные файлы обходятся стороной и никогда не удаляются.

---

## Как это устроено

1. **Один слой рисования для всех программ.** `ui/` (`winrust-ui`) — наш: Direct2D и DirectWrite, DirectComposition для панели и её окон, своя рамка окна с макетами Snap и виджеты, логика которых проверяется без окна.
2. **Картинки, которые можно проверить.** Любое окно рисует себя в PNG без окна (`--render`), проходит все свои состояния в обеих темах (`--render-all`), сверяет себя с живым путём (`--selftest`) и замеряет кадры (`--bench`).
3. **Оболочка без Проводника.** Когда оболочка — rust-explorer, сеанс держит `rs-shell`. Страницам Windows, которые открываются только при Проводнике, его одалживают на время, с вашими обычными правами.
4. **Обычные права для запускаемого.** Панель может работать с повышенными правами, но всё, что она запускает, получает токен сеанса: ваши программы никогда не наследуют права администратора.
5. **События, а не опрос.** Панель следит за событиями окон, а не перебирает их по таймеру, об изменениях в папках узнаёт из уведомлений, и пока ничего не меняется, ничего не рисуется.
6. **Всё можно откатить.** Каждое исходное значение сохраняется до изменения и возвращается при удалении; если панель упадёт, reshell вернёт панель задач.

```mermaid
flowchart LR
  installer["WinRust.exe<br/>установщик · обновления · откат"]
  subgraph shell["Оболочка"]
    bar["topbar<br/>панель · Пуск · окна"]
    rsshell["rs-shell<br/>держит сеанс"]
    reshell["reshell<br/>горячие клавиши · сторож"]
    explorer["rust-explorer<br/>файлы · рабочий стол"]
  end
  subgraph apps["Приложения"]
    term["rs-term<br/>Терминал"]
    settings["rust-settings"]
    taskmgr["rtaskmgr"]
    search["rust-search"]
    disk["WinRust Disk"]
    photos["Просмотр фото"]
    video["Видеоплеер"]
    tools["Программы Windows<br/>Блокнот · Калькулятор · События<br/>Устройства · Реестр · Диски"]
  end
  ui[("winrust-ui<br/>Direct2D · DirectComposition · виджеты")]
  installer -- "ставит, сохраняет исходное" --> shell
  installer --> apps
  reshell -- "возвращает панель задач" --> bar
  rsshell -- "держит рабочий стол, одалживает Проводник" --> explorer
  shell --> ui
  apps --> ui
```

## Цифры

Один компьютер (Windows 11, ноутбук на Ryzen, NTFS на SSD); порядок величин, а не лабораторные замеры.

| Что | Windows | WinRust:RE | |
|---|---|---|---|
| Найти файл на всём C: (rust-search против `dir /s` по одной папке) | 8 340 мс | 45 мс | **в 185 раз быстрее** |
| Скопировать 5 000 мелких файлов, ~160 МБ (свой копировщик против IFileOperation) | 16,3 с | 2,3 с | **в 7 раз быстрее** |
| Упаковать те же файлы в ZIP (против `Compress-Archive`) | 48,4 с | 0,75 с | **в 64 раза быстрее** |
| Скопировать один файл на 1 ГБ | 0,58 с | 0,60 с | одинаково |
| Exe файлового менеджера | 3 280 КБ (explorer.exe) | 2 512 КБ | на 23% меньше |
| Exe Диспетчера задач | 5 791 КБ (Taskmgr.exe) | 2 020 КБ | на 65% меньше |

Поиск читает готовый индекс MFT (около 50 МБ памяти), а `dir` обходит диск. Цифры копирования и ZIP — из `cargo test -p rust-explorer --release bench -- --ignored`.

---

## Разработчикам

```
src/          установщик (plugin-launcher.exe, в релизе WinRust.exe): таблица PLUGINS, install/, update/, ui/
common/       winrust-common: языки (t!/tf!), стили и палитры, реестр, процессы, чтение MFT
ui/           winrust-ui: хост окна, рендерер Direct2D/DirectComposition, виджеты, --render/--selftest/--bench
plugins/      по крейту на программу: topbar, rust-explorer, rs-shell, rust-settings, rs-wallpaper, rtaskmgr-win32, winrust-disk, photoview,
              videoview, rust-term, rust-search (свой workspace), rs-du, debloat, purge,
              rs-notepad, rs-calc, rs-events, rs-devices, rs-regedit, rs-diskmgmt, rs-mmc (программы Windows)
ReShell/      reshell: горячие клавиши рабочего стола и сторож панели
scripts/      сборка, обновление одного плагина, релиз, значки, картинки для README
```

### Сборка

Windows x64, Rust 1.100+ с тулчейном MSVC.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1   # плагины -> payload\ -> target\release\plugin-launcher.exe
cargo test --workspace --release                                   # и: cd plugins\rust-search; cargo test --release
```

`build-plugins.ps1` собирает только плагины, `update-plugin.ps1 <плагин>` пересобирает и переустанавливает один, `user-mode.ps1` запускает части оболочки поверх Проводника без прав администратора, `readme-shots.py` рисует картинки этой страницы.

### Посмотреть окно, не запуская его

```powershell
target\release\topbar.exe --render-panel out.png start state=picker scale=1.5
target\release\rs-term.exe --render out.png state=blocks light
target\release\rtaskmgr-win32.exe --render-all shots\        # все состояния, тёмные и светлые, 1x и 1.5x
```

### Командная строка (администратор)

```
plugin-launcher list
plugin-launcher install <плагин>... --yes     (или `all`; без --yes только выводит предупреждения)
plugin-launcher install <плагин>... --dry-run --json   (JSON того, что сделает install, по порядку; ничего не меняет; нужны оба ключа)
plugin-launcher uninstall <плагин>
plugin-launcher rollback --yes                (удалить всё)
plugin-launcher autoupdate                    (одна проверка обновлений сейчас)
plugin-launcher autoupdate now                (проверка и при выключенном автообновлении; спросит перед установкой)
plugin-launcher autoupdate on|off            (переключатель автообновления)
```

Новый плагин: крейт в `plugins/`, строка в `payload.txt`, пара install/uninstall в `src/install/`, которая сначала сохраняет исходные значения, и запись в `PLUGINS`.

---

## WinRust:RE и WinRust

WinRust:RE начался в ноябре 2026 года как форк [WinRust](https://github.com/HuhDept/WinRust). Сегодня это самостоятельный проект.

| | |
|---|---|
| **Код** | Около 280 000 строк на Rust. Форк начинался с 45 000, и больше половины из них уже нет. |
| **Дизайн** | Свой вид, единый для всех окон, и свой слой рисования. |
| **Решения** | Свои планы, структура кода, релизы и номера версий. |
| **Лицензия и правила** | [MIT](LICENSE-MIT) или [Apache-2.0](LICENSE-APACHE), как записано в этом репозитории. Если WinRust поменяет свою лицензию, заявления или правила, наши останутся прежними. |

Если идея или исправление оттуда нам подходит, берём и отмечаем это в коде. Ошибки и идеи по WinRust:RE пишите в [наши issues](https://github.com/limeflash/winrust-re/issues).

## Благодарности

WinRust:RE вырос из [WinRust](https://github.com/HuhDept/WinRust) от Lemxy и HuhDept. Основа установщика, rust-search, копировщик файлов и большая часть ранней системной работы пришли из этого проекта и от его [участников](CONTRIBUTORS.md). Спасибо!

## Лицензия

На ваш выбор: [MIT](LICENSE-MIT) или [Apache-2.0](LICENSE-APACHE).
