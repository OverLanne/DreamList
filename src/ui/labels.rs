//! Russian interface copy. Stable keys are shared by controls and tooltips when their text matches.
//! Keep format templates with their named arguments for the future locale catalog.

pub const NOTE_ALL_ATTACHMENTS: &str = "Все вложения";
pub const NOTE_MEDIA_LIST: &str = "Список";
pub const NOTE_MEDIA_GRID: &str = "Карточки";
pub const NOTE_OPEN_MEDIA: &str = "Открыть";
pub const NOTE_MOVE_MEDIA_UP: &str = "Переместить выше";
pub const NOTE_MOVE_MEDIA_DOWN: &str = "Переместить ниже";
pub const CINEMA_SEARCH_TITLE_OR_CHRONOLOGY: &str = "Поиск по названию тайтла или хронологии";
pub const CINEMA_RATING_FILTER: &str = "Рейтинг";
pub const CINEMA_RATING_INVALID: &str = "Введите число от 0 до 10 с точностью до десятых";
pub const CINEMA_RATING_PLACEHOLDER: &str = "0–10";
pub const CLEAR_ALL_TRASH: &str = "Очистить всю корзину?";
pub const CLEAR_ALL_TRASH_DETAIL: &str =
    "Заметки и тайтлы из корзины будут удалены вместе с вложениями, обложками и связями.";

pub const ABZATS: &str = "Абзац";
pub const ANIME: &str = "Аниме";
pub const ANONSIROVAN_SEZON: &str = "Анонсирован сезон";
pub const ANONS_NOVOGO_SEZONA: &str = "Анонс нового сезона";
pub const APREL: &str = "Апрель";
pub const ARKHIV: &str = "архив";
pub const ARKHIVA: &str = "архива";
pub const ARKHIVOV: &str = "архивов";
pub const ARKHIVY: &str = "Архивы";
pub const ARKHIVY_OTKATA_BUDUT_UDALENY_BEZVOZVRATNO: &str =
    "Архивы отката будут удалены безвозвратно. Рабочая библиотека сохранится.";
pub const ARKHIVY_POYAVYATSYA_PRI_OBNOVLENII_FORMATA: &str =
    "Архивы появятся при обновлении формата библиотеки.";
pub const AVGUST: &str = "Август";
pub const AVTOMATICHESKI: &str = "Автоматически";
pub const BEZ_KATEGORII: &str = "Без категории";
pub const BEZ_NAZVANIYA: &str = "Без названия";
pub const BEZ_TEGOV: &str = "Без тегов";
pub const BEZ_VKLADOK: &str = "Без вкладок";
pub const BIBLIOTEKA: &str = "Библиотека";
pub const BIBLIOTEKA_NEDOSTUPNA: &str = "Библиотека недоступна";
pub const BIBLIOTEKA_NE_PODKLYUCHENA: &str = "Библиотека не подключена";
pub const CHAST: &str = "Часть";
pub const CHASTEY: &str = "частей";
pub const CHASTI: &str = "части";
pub const CHASTI_2: &str = "Части";
pub const CHAST_2: &str = "часть";
pub const CHT: &str = "Чт";
pub const DATA_DD_MM_GGGG: &str = "Дата: ДД.ММ.ГГГГ";
pub const DATA_DD_MM_GGGG_CHCH: &str =
    "Дата: ДД.ММ.ГГГГ ЧЧ:ММ +03:00; проверьте день, время и смещение";
pub const DATA_IZMENENIYA: &str = "Дата изменения";
pub const DATA_I_KOLLEKTSIYA: &str = "Дата и коллекция";
pub const DATA_I_VREMYA_ZAPISI: &str = "Дата и время записи";
pub const DATA_UDALENIYA_NEIZVESTNA: &str = "Дата удаления неизвестна";
pub const DATA_ZAPISI: &str = "Дата записи";
pub const DD_MM_GGGG_CHCH_MM: &str = "ДД.ММ.ГГГГ ЧЧ:ММ ±ЧЧ:ММ";
pub const DD_MM_GGGG_ILI_GOD: &str = "ДД.ММ.ГГГГ или год";
pub const DEKABR: &str = "Декабрь";
pub const DEMONSTRATSIONNAYA_BIBLIOTEKA: &str = "Демонстрационная библиотека";
pub const DEMONSTRATSIONNAYA_BIBLIOTEKA_IZMENENIYA_NE_ZAPISYVAYUTSYA: &str =
    "Демонстрационная библиотека · изменения не записываются на диск";
pub const DLYA_KHRONOLOGII: &str = "Для хронологии";
pub const DLYA_OTKRYTIYA_ETOY_BIBLIOTEKI_NUZHNA: &str =
    "Для открытия этой библиотеки нужна более новая версия DreamList.";
pub const DOBAVIT: &str = "Добавить";
pub const DOBAVIT_CHAST: &str = "Добавить часть";
pub const DOBAVIT_PROIZVEDENIE: &str = "＋ Добавить произведение";
pub const DOBAVIT_PROIZVEDENIE_V_KHRONOLOGIYU: &str = "Добавить произведение в хронологию";
pub const DOBAVIT_SEZON: &str = "Добавить сезон";
pub const DOBAVIT_SEZON_ILI_CHAST_K: &str = "Добавить сезон или часть к этому произведению";
pub const DOBAVIT_TAYTL: &str = "Добавить тайтл";
pub const DOBAVIT_ZAMETKU: &str = "Добавить заметку";
pub const DOBAV_TE_OPISANIE_NAZVANIE_ILI_ZAMECHANIE: &str =
    "Добавьте описание, название или замечание";
pub const DOBAV_TE_PERVYY_FIL_M_ILI_SEZON: &str = "Добавьте первый фильм или сезон.";
pub const DOSMOTRET: &str = "Досмотреть";
pub const DREAMLIST: &str = "DreamList";
pub const MIGRATION_ARCHIVE: &str = "Сохранить архив";
pub const MIGRATION_BEFORE: &str = "До начала изменений";
pub const MIGRATION_MOVE: &str = "Перенести заметки и вложения";
pub const MIGRATION_DESTINATION: &str = "В отдельную папку внутри библиотеки";
pub const MIGRATION_CURRENT: &str = "Обновить текущую папку";
pub const MIGRATION_EMPTY: &str = "Начать с пустой библиотеки";
pub const MIGRATION_EXISTING: &str = "Выбрать существующую папку";
pub const MIGRATION_NEW_DETAIL: &str =
    "Выберите место для новой библиотеки. Текущая папка останется без изменений.";
pub const MIGRATION_OTHER_DETAIL: &str =
    "Выберите папку с другой библиотекой DreamList. Текущая папка останется без изменений.";
pub const DREAMLIST_SNACHALA_SOKHRANIT_ARKHIV_ZATEM_2: &str =
    "DreamList сначала сохранит архив, затем разделит сезоны и произведения, сохранив их порядок.";
pub const ETA_KARTOCHKA_SEYCHAS_OPTIMIZIRUETSYA_POPROBUYTE: &str =
    "Эта карточка сейчас оптимизируется. Попробуйте через несколько секунд.";
pub const FAYLY_ZAMETKI_I_EYO_SVYAZI: &str = "Файлы заметки и её связи будут удалены.";
pub const FAYL_NEDOSTUPEN: &str = "Файл недоступен";
pub const FEVRAL: &str = "Февраль";
pub const FIL_M: &str = "Фильм";
pub const FIL_M_2: &str = "фильм";
pub const FIL_TROVAT_PO_TEGU: &str = "Фильтровать по тегу";
pub const FIL_TRY: &str = "Фильтры";
pub const FONOVAYA_OPTIMIZATSIYA_OSTANOVLENA: &str = "Фоновая оптимизация остановлена";
pub const FONOVAYA_OPTIMIZATSIYA_ZAVERSHENA: &str = "Фоновая оптимизация завершена";
pub const FOTO: &str = "Фото";
pub const GB: &str = "ГБ";
pub const GLAVNAYA: &str = "Главная";
pub const GOTOVO: &str = "Готово";
pub const GRUPPIROVAT_PO_TEGAM: &str = "Группировать по тегам";
pub const IMPORT_OTMENYON: &str = "Импорт отменён";
pub const INDEKS: &str = "Индекс";
pub const INDEKS_USKORYAET_ZAGRUZKU_I_POISK: &str =
    "Индекс ускоряет загрузку и поиск. Карточки хранятся в папке библиотеки.";
pub const ISKLYUCHIT: &str = "Исключить";
pub const IYUL: &str = "Июль";
pub const IYUN: &str = "Июнь";
pub const IZMENENIYA_TAYTLA_SOKHRANENY: &str = "Изменения тайтла сохранены";
pub const IZMENENIYA_ZAMETKI_SOKHRANENY: &str = "Изменения заметки сохранены";
pub const IZMENENO: &str = "Изменено";
pub const IZ_ARKHIVA: &str = "Из архива";
pub const IZ_ETOY_KARTOCHKI: &str = "Из этой карточки";
pub const KALENDAR: &str = "Календарь";
pub const KARTOCHKA_OBLOZHKA_I_EYO_SVYAZI: &str = "Карточка, обложка и её связи будут удалены.";
pub const KARTOCHKA_SOKHRANENA_OCHISTKA_SLUZHEBNYKH_FAYLOV: &str =
    "Карточка сохранена. Очистка служебных файлов будет повторена при открытии библиотеки.";
pub const KARTOCHKA_TAYTLA: &str = "Карточка тайтла";
pub const KARTOCHKA_ZAKRYTA: &str = "Карточка закрыта";
pub const KATEGORII: &str = "Категории";
pub const KATEGORIYA: &str = "Категория";
pub const KATEGORIYA_OTSUTSTVUET: &str = "Категория отсутствует";
pub const KATEGORIYA_S_TAKIM_NAZVANIEM_UZHE: &str = "Категория с таким названием уже есть";
pub const KATEGORIY_NET: &str = "Категорий нет";
pub const KB: &str = "КБ";
pub const KHRANILISHCHE: &str = "Хранилище";
pub const KHRONOLOGIYA: &str = "Хронология";
pub const KINOTEKA: &str = "Кинотека";
pub const KINOTEKA_OTKRYTA_DLYA_PROSMOTRA_OBNOVITE: &str =
    "Кинотека открыта для просмотра. Обновите связи, чтобы редактировать карточки.";
pub const KOLLEKTSII: &str = "Коллекции";
pub const KOLLEKTSII_OPREDELYAYUT_VKLADKU_V_KOTOROY: &str =
    "Коллекции определяют вкладку, в которой отображается карточка.";
pub const KOLLEKTSIYA: &str = "Коллекция";
pub const KOROTKOE_NAZVANIE: &str = "Короткое название";
pub const KORZINA: &str = "Корзина";
pub const KORZINA_OBNOVLENA: &str = "Корзина обновлена";
pub const KORZINA_OCHISHCHENA: &str = "Корзина очищена";
pub const KORZINA_PUSTA: &str = "Корзина пуста";
pub const KURSIV: &str = "Курсив";
pub const LESTNITSA_V_OBLAKAKH: &str = "Лестница в облаках";
pub const LYUBOY_TEG: &str = "Любой тег";
pub const MARKIROVANNYY_SPISOK: &str = "Маркированный список";
pub const MART: &str = "Март";
pub const MAY: &str = "Май";
pub const MB: &str = "МБ";
pub const MEDIA: &str = "Медиа";
pub const MEN_SHE_5_S: &str = "Меньше 5 с";
pub const MOYA_BIBLIOTEKA: &str = "Моя библиотека";
pub const NACHALO_DIAPAZONA_POZZHE_KONTSA: &str = "Начало диапазона позже конца";
pub const NACHAT_PROSMOTR: &str = "Начать просмотр";
pub const NASTROIT_SVYAZI: &str = "Настроить связи";
pub const NASTROYKI: &str = "Настройки";
pub const NASTROYKI_SOKHRANENY: &str = "Настройки сохранены";
pub const PROIZVEDENIYA: &str = "Произведения";
pub const PORYADOK_POKAZA: &str = "Порядок показа";
pub const WATCH_ORDER_CARD: &str = "карточка";
pub const WATCH_ORDER_CARDS_FEW: &str = "карточки";
pub const WATCH_ORDER_CARDS_MANY: &str = "карточек";
pub const TRASHED_TITLE: &str = "В корзине";
pub const PRIMENIT: &str = "Применить";
pub const NAYTI_ILI_SOZDAT: &str = "Найти или создать";
pub const NAYTI_PO_NAZVANIYU_V_KINOTEKE: &str = "Найти по названию в Кинотеке";
pub const NAYTI_TEG: &str = "Найти тег";
pub const NAZAD: &str = "Назад";
pub const NAZHMITE_DOBAVIT_ZAMETKU_CHTOBY_SOZDAT: &str =
    "Нажмите «Добавить заметку», чтобы создать первую карточку";
pub const NAZVANIE: &str = "Название";
pub const NAZVANIE_KHRONOLOGII: &str = "Название хронологии";
pub const NAZVANIE_NEOBYAZATEL_NO: &str = "Название (необязательно)";
pub const NAZVANIE_NE_MOZHET_BYT_PUSTYM: &str = "Название не может быть пустым";
pub const NEBOL_SHOY_FRAGMENT_SNA_N_NZDES: &str =
    "Небольшой фрагмент сна.\n\nЗдесь остаются детали, которые хочется запомнить.";
pub const NESOKHRANYONNYE_IZMENENIYA_BUDUT_POTERYANY: &str =
    "Несохранённые изменения будут потеряны.";
pub const NEZAVISIMAYA_KHRONOLOGIYA: &str = "Независимая хронология";
pub const NE_PODKLYUCHENA: &str = "Не подключена";
pub const NE_SOKHRANYAT: &str = "Не сохранять";
pub const NE_UDALOS_NAYTI_PAPKU_NASTROEK: &str = "Не удалось найти папку настроек";
pub const NE_UDALOS_OTKRYT_BIBLIOTEKU: &str = "Не удалось открыть библиотеку";
pub const NICHEGO_NE_NAYDENO: &str = "Ничего не найдено";
pub const NIZHE: &str = "Ниже";
pub const NOCHNOY_POEZD: &str = "Ночной поезд";
pub const NOVAYA_KARTOCHKA: &str = "Новая карточка";
pub const NOVAYA_KATEGORIYA: &str = "Новая категория";
pub const NOVAYA_ZAPIS: &str = "Новая запись";
pub const NOYABR: &str = "Ноябрь";
pub const NUMEROVANNYY_SPISOK: &str = "Нумерованный список";
pub const OBLOZHKA: &str = "Обложка";
pub const OBLOZHKU: &str = "обложку";
pub const OBNOVIT_SVYAZI: &str = "Обновить связи";
pub const OBNOVIT_SVYAZI_KINOTEKI: &str = "Обновить связи Кинотеки?";
pub const OBNOVIT_ZDES: &str = "Обновить здесь";
pub const OBNOVLYAEM: &str = "Обновляем…";
pub const OBRABOTKA: &str = "Обработка…";
pub const OCHISTIT_KORZINU: &str = "Очистить корзину";
pub const OCHISTIT_KORZINU_ZAMETOK: &str = "Очистить корзину заметок?";
pub const OCHISTIT_POISK_TEGOV: &str = "Очистить поиск тегов";
pub const OCHISTIT_PREV_YU: &str = "Очистить превью";
pub const OCHISTIT_STILI_ABZATSA: &str = "Очистить стили абзаца";
pub const OCHISTIT_VSE: &str = "Очистить все";
pub const OCHISTIT_VSYO: &str = "Очистить всё";
pub const OCHISTIT_ZAPISI: &str = "Очистить записи";
pub const OKTYABR: &str = "Октябрь";
pub const OPISANIE: &str = "Описание";
pub const OPTIMIZATSIYA_V_FONE: &str = "Оптимизация в фоне";
pub const OPTIMIZATION_CHECK_STAGE: &str = "1 из 2";
pub const OPTIMIZATION_APPLY_STAGE: &str = "2 из 2";
pub const OPTIMIZATSIYA_ZAVERSHENA_FAYLY_UZHE_PROVERENY: &str =
    "Оптимизация завершена. Файлы уже проверены.";
pub const OPTIMIZIROVAT: &str = "Оптимизировать";
pub const ORGANIZATSIYA: &str = "Организация";
pub const OSHIBKA: &str = "Ошибка";
pub const OSNOVNAYA_OTSENKA: &str = "Основная оценка";
pub const OSTANAVLIVAEM: &str = "Останавливаем…";
pub const OSTAV_TE_NE_BOLEE_ODNOY_KOLLEKTSII: &str = "Оставьте не более одной коллекции";
pub const OTDEL_NYY_TAYTL: &str = "Отдельный тайтл";
pub const OTKRYT_DRUGUYU: &str = "Открыть другую…";
pub const OTKRYT_DRUGUYU_BIBLIOTEKU: &str = "Открыть другую библиотеку";
pub const OTKRYT_KARTOCHKU_IZ_PODBORKI: &str = "Открыть карточку из подборки";
pub const OTKRYT_KHRANILISHCHE: &str = "Открыть хранилище";
pub const OTKRYT_KORZINU: &str = "Открыть корзину";
pub const OTKRYT_OBLOZHKU: &str = "Открыть обложку";
pub const OTKRYT_PAPKU_V_FINDER: &str = "Открыть папку в Finder";
pub const OTKRYT_SUSHCHESTVUYUSHCHUYU_BIBLIOTEKU: &str = "Открыть существующую библиотеку";
pub const OTLOZHIT_OBNOVLENIE: &str = "Отложить обновление";
pub const OTMENA: &str = "Отмена";
pub const OTMENA_IMPORTA: &str = "Отмена импорта…";
pub const OTMENA_IMPORTA_PERED_PEREKHODOM: &str = "Отмена импорта перед переходом…";
pub const OTMENIT_IMPORT: &str = "Отменить импорт";
pub const OTMENIT_IZMENENIYA: &str = "Отменить изменения";
pub const OTMENIT_OPTIMIZATSIYU: &str = "Отменить оптимизацию";
pub const OTMETKA_OBNOVLENA: &str = "Отметка обновлена";
pub const OTMETKI: &str = "Отметки";
pub const OTSENIVAEM_VREMYA: &str = "Оцениваем время…";
pub const OTSENKA_SOKHRANENA: &str = "Оценка сохранена";
pub const OTVYAZAT_CHAST: &str = "Отвязать часть";
pub const OTVYAZAT_PROIZVEDENIE: &str = "Отвязать произведение";
pub const OTVYAZAT_SEZON: &str = "Отвязать сезон";
pub const PAPKA_NASTROEK_NEDOSTUPNA: &str = "Папка настроек недоступна";
pub const PAPKA_NASTROEK_NEDOSTUPNA_2: &str = "Папка настроек недоступна.";
pub const PEREKLYUCHAET_SVETLUYU_I_TYOMNUYU_PALITRY: &str = "Переключает светлую и тёмную палитры.";
pub const PEREMESTIT_NAZAD: &str = "Переместить назад";
pub const PEREMESTIT_NIZHE: &str = "Переместить ниже";
pub const PEREMESTIT_PROIZVEDENIE_NIZHE: &str = "Переместить произведение ниже";
pub const PEREMESTIT_PROIZVEDENIE_VYSHE: &str = "Переместить произведение выше";
pub const PEREMESTIT_VPERYOD: &str = "Переместить вперёд";
pub const PEREMESTIT_VYSHE: &str = "Переместить выше";
pub const PEREMESTIT_V_KORZINU: &str = "Переместить в корзину?";
pub const PEREMESTIT_V_KORZINU_2: &str = "Переместить в корзину";
pub const PERENESTI_BIBLIOTEKU: &str = "Перенести библиотеку";
pub const PERENESTI_BIBLIOTEKU_V_NOVYY_FORMAT: &str = "Перенести библиотеку в новый формат?";
pub const PERESTROIT_INDEKS: &str = "Перестроить индекс";
pub const PN: &str = "Пн";
pub const PODBORKI: &str = "Подборки";
pub const PODBORKA_POYAVITSYA_POSLE_PERVOY_ZAPISI: &str = "Подборка появится после первой записи";
pub const PODGOTOVKA_VLOZHENIY: &str = "Подготовка вложений…";
pub const PODKHODYASHCHIKH_KARTOCHEK_NET: &str = "Подходящих карточек нет";
pub const PODKLYUCHAETSYA: &str = "Подключается";
pub const PODKLYUCHENA: &str = "Подключена";
pub const PODKLYUCHITE_BIBLIOTEKU_V_NASTROYKAKH: &str = "Подключите библиотеку в настройках.";
pub const PODKLYUCHITE_PAPKU_S_VASHEY_BIBLIOTEKOY: &str =
    "Подключите папку с вашей библиотекой в настройках";
pub const PODOZHDITE: &str = "Подождите…";
pub const POISK_PO_NAZVANIYU: &str = "Поиск по названию";
pub const POISK_PO_ZAMETKAM_ILI_KARTOCHKI: &str = "Поиск по заметкам или № карточки";
pub const POKAZAT: &str = "Показать";
pub const POKA_NET: &str = "Пока нет";
pub const POPROBUYTE_IZMENIT_POISK_ILI_VKLADKU: &str = "Попробуйте изменить поиск или вкладку";
pub const POSLEDNYAYA_SERIYA: &str = "Последняя серия";
pub const POSLE_OBNOVLENIYA_DLYA_REDAKTIROVANIYA_KINOTEKI: &str =
    "После обновления для редактирования Кинотеки потребуется новая версия DreamList.";
pub const POSLE_PERENOSA_DLYA_OTKRYTIYA_BIBLIOTEKI: &str =
    "После переноса библиотеку можно будет открыть только в новой версии DreamList.";
pub const PO_DD_MM_GGGG: &str = "По · ДД.ММ.ГГГГ";
pub const PO_NAZVANIYU_OPISANIYU_ILI: &str = "По названию, описанию или №";
pub const PO_UBYVANIYU: &str = "По убыванию";
pub const PO_VOZRASTANIYU: &str = "По возрастанию";
pub const PREDYDUSHCHEE_VLOZHENIE: &str = "Предыдущее вложение";
pub const PREDYDUSHCHIY_MESYATS: &str = "Предыдущий месяц";
pub const PREKRASHCHYON: &str = "Прекращён";
pub const PREM_ERA: &str = "Премьера";
pub const PREV_YU: &str = "Превью";
pub const PRIKREPIT: &str = "Прикрепить";
pub const PRIKREPIT_FOTO_ILI_VIDEO: &str = "Прикрепить фото или видео";
pub const PRODOLZHAETSYA: &str = "Продолжается";
pub const PRODOLZHIT: &str = "Продолжить";
pub const PROSMOTRENO: &str = "Просмотрено";
pub const PROSMOTRENO_SERIY: &str = "Просмотрено серий";
pub const PROSMOTRET_VLOZHENIE: &str = "Просмотреть вложение";
pub const PROVERKA_NE_ZAVERSHENA: &str = "проверка не завершена";
pub const PROVERKA_V_FONE: &str = "проверка в фоне";
pub const PROVERYAEM_BIBLIOTEKU: &str = "Проверяем библиотеку…";
pub const PROVERYAEM_FAYLY_I_INDEKS: &str = "Проверяем файлы и индекс";
pub const PROVERYAEM_VIDEO: &str = "Проверяем видео…";
pub const PT: &str = "Пт";
pub const RABOCHAYA_BIBLIOTEKA: &str = "Рабочая библиотека";
pub const RASKRYT_GRUPPU: &str = "Раскрыть группу";
pub const RAZMER_BIBLIOTEKI_PREV_YU_I_ARKHIVY: &str = "Размер библиотеки, превью и архивы отката.";
pub const RAZVERNUT_BLOK_MEDIA: &str = "Развернуть блок медиа";
pub const REDAKTIROVANIE_TAYTLA: &str = "Редактирование тайтла";
pub const REDAKTIROVAT: &str = "Редактировать";
pub const REYTING: &str = "Рейтинг";
pub const RYADOM_S_TEKUSHCHEY_BIBLIOTEKOY: &str = "Рядом с текущей библиотекой";
pub const SB: &str = "Сб";
pub const SBROSIT_POISK_I_FIL_TRY: &str = "Сбросить поиск и фильтры";
pub const SENTYABR: &str = "Сентябрь";
pub const SERIAL: &str = "Сериал";
pub const SERIALY: &str = "Сериалы";
pub const SERIY: &str = "серий";
pub const SESSIYA_BIBLIOTEKI_NEDOSTUPNA: &str = "Сессия библиотеки недоступна";
pub const SESSIYA_KARTOCHKI_NEDOSTUPNA: &str = "Сессия карточки недоступна";
pub const SEZON: &str = "Сезон";
pub const SEZONA: &str = "сезона";
pub const SEZONOV: &str = "сезонов";
pub const SEZONY: &str = "Сезоны";
pub const SEZON_2: &str = "сезон";
pub const SKACHANO: &str = "Скачано";
pub const SKACHANO_2: &str = "Скачано  ×";
pub const SKRYT_PODROBNOSTI: &str = "Скрыть подробности";
pub const SLEDUYUSHCHEE_VLOZHENIE: &str = "Следующее вложение";
pub const SLEDUYUSHCHIY_MESYATS: &str = "Следующий месяц";
pub const SNACHALA_OBNOVITE_SVYAZI_V_KINOTEKE: &str = "Сначала обновите связи в Кинотеке.";
pub const SNACHALA_PODKLYUCHITE_FAYLOVUYU_BIBLIOTEKU: &str =
    "Сначала подключите файловую библиотеку";
pub const SNYAT: &str = "Снять";
pub const SNYAT_FIL_TR: &str = "Снять фильтр";
pub const SNYAT_VYBOR: &str = "Снять выбор";
pub const SOKHRANENIE: &str = "Сохранение…";
pub const SOKHRANIT: &str = "Сохранить";
pub const SOKHRANITE_PRAVKI_PERED_VYKHODOM_IZ: &str = "Сохраните правки перед выходом из карточки.";
pub const SOKHRANIT_IZMENENIYA: &str = "Сохранить изменения?";
pub const SOKHRANIT_KARTOCHKU: &str = "Сохранить карточку";
pub const SOKHRANIT_ZAMETKU: &str = "Сохранить заметку";
pub const SOKRASHCHAET_PEREKHODY_I_EFFEKTY_NAVEDENIYA: &str =
    "Сокращает переходы и эффекты наведения.";
pub const SOOBSHCHENIE: &str = "Сообщение";
pub const SORTIROVKA: &str = "Сортировка";
pub const SOSTOYANIE_VYPUSKA: &str = "Состояние выпуска";
pub const SOZDANO: &str = "Создано";
pub const SOZDAT: &str = "Создать";
pub const SOZDAT_BIBLIOTEKU_V_PUSTOY_PAPKE: &str = "Создать библиотеку в пустой папке";
pub const SOZDAT_NOVUYU_PAPKU: &str = "Создать новую папку";
pub const SOZDAT_OBNOVLYONNUYU_KOPIYU: &str = "Создать обновлённую копию";
pub const SOZDAT_TEG: &str = "Создать тег";
pub const SOZDAYOM_I_PROVERYAEM_ZIP_ARKHIV: &str = "Создаём и проверяем ZIP-архив…";
pub const SPRAVOCHNIK_OBNOVLYON: &str = "Справочник обновлён";
pub const SR: &str = "Ср";
pub const STATUSY: &str = "Статусы";
pub const STATUS_PROSMOTRA_OBNOVLYON: &str = "Статус просмотра обновлён";
pub const STIL: &str = "Стиль";
pub const SVERNUT_BLOK_MEDIA: &str = "Свернуть блок медиа";
pub const SVERNUT_GRUPPU: &str = "Свернуть группу";
pub const SVETLAYA_TEMA: &str = "Светлая тема";
pub const SVETLAYA_TEMA_VKLYUCHENA_PEREKLYUCHAET_SVETLUYU: &str =
    "Светлая тема включена. Переключает светлую и тёмную палитры.";
pub const SVETLAYA_TEMA_VYKLYUCHENA_PEREKLYUCHAET_SVETLUYU: &str =
    "Светлая тема выключена. Переключает светлую и тёмную палитры.";
pub const SVET_V_OKNE: &str = "Свет в окне";
pub const SVYAZANNAYA_KARTOCHKA_NEDOSTUPNA: &str = "Связанная карточка недоступна";
pub const SVYAZEY_POKA_NET: &str = "Связей пока нет";
pub const SVYAZI: &str = "Связи";
pub const SVYAZI_S_ETIMI_ZAMETKAMI_TOZHE: &str = "Связи с этими заметками тоже будут удалены.";
pub const SZHAT_V_ZIP: &str = "Сжать в ZIP";
pub const SZHIMAEM_VLOZHENIYA_I_OBLOZHKI_ETO: &str =
    "Сжимаем вложения и обложки. Это может занять несколько минут.";
pub const S_ANONSOM_SEZONA: &str = "С анонсом сезона";
pub const S_ANONSOM_SEZONA_2: &str = "С анонсом сезона  ×";
pub const S_DD_MM_GGGG: &str = "С · ДД.ММ.ГГГГ";
pub const TAYTLY_PO_ETIM_FIL_TRAM_NE: &str = "Тайтлы по этим фильтрам не найдены.";
pub const TAYTL_MOZHNO_BUDET_VOSSTANOVIT_IZ: &str = "Тайтл можно будет восстановить из корзины.";
pub const TAYTL_SOZDAN: &str = "Тайтл создан";
pub const TAYTL_UDALYON_I_NAKHODITSYA_V: &str = "Тайтл удалён и находится в корзине";
pub const TAYTL_UDALYON_NAVSEGDA: &str = "Тайтл удалён навсегда";
pub const TAYTL_VOSSTANOVLEN_IZ_KORZINY: &str = "Тайтл восстановлен из корзины";
pub const TEGI: &str = "Теги";
pub const TEGI_POMOGAYUT_NAKHODIT_I_GRUPPIROVAT: &str =
    "Теги помогают находить и группировать заметки.";
pub const TEKUSHCHAYA_KARTOCHKA: &str = "Текущая карточка";
pub const TEKUSHCHEE_PROIZVEDENIE: &str = "Текущее произведение";
pub const TEKUSHCHIY: &str = "  ·  текущий";
pub const TEMA_SOKHRANENA: &str = "Тема сохранена";
pub const TIKHIY_BEREG: &str = "Тихий берег";
pub const UBRAT_OBLOZHKU: &str = "Убрать обложку";
pub const UBRAT_SVYAZ: &str = "Убрать связь";
pub const UBRAT_VLOZHENIE: &str = "Убрать вложение";
pub const UDALENIE_NEOBRATIMO: &str = "Удаление необратимо.";
pub const UDALIT: &str = "Удалить";
pub const UDALIT_ARKHIV: &str = "Удалить архив?";
pub const UDALIT_ARKHIV_2: &str = "Удалить архив";
pub const UDALIT_IZ_SPRAVOCHNIKA: &str = "Удалить из справочника";
pub const UDALIT_KATEGORIYU: &str = "Удалить категорию?";
pub const UDALIT_KOLLEKTSIYU: &str = "Удалить коллекцию?";
pub const UDALIT_NAVSEGDA: &str = "Удалить навсегда";
pub const UDALIT_TAYTL_NAVSEGDA: &str = "Удалить тайтл навсегда?";
pub const UDALIT_TEG: &str = "Удалить тег?";
pub const UDALIT_VSE: &str = "Удалить все";
pub const UDALIT_VSE_ARKHIVY: &str = "Удалить все архивы?";
pub const UDALIT_ZAMETKU_NAVSEGDA: &str = "Удалить заметку навсегда?";
pub const UDALYAEM: &str = "Удаляем…";
pub const UDALYONNYE_KARTOCHKI_MOZHNO_VOSSTANOVIT_ILI: &str =
    "Удалённые карточки можно восстановить или удалить навсегда.";
pub const UMEN_SHENIE_ANIMATSIY_VKLYUCHENO_SOKRASHCHAET_PEREKHODY: &str =
    "Уменьшение анимаций включено. Сокращает переходы и эффекты наведения.";
pub const UMEN_SHENIE_ANIMATSIY_VYKLYUCHENO_SOKRASHCHAET_PEREKHODY: &str =
    "Уменьшение анимаций выключено. Сокращает переходы и эффекты наведения.";
pub const UMEN_SHIT: &str = "Уменьшить";
pub const UMEN_SHIT_ANIMATSII: &str = "Уменьшить анимации";
pub const UPRAVLENIE_KOLLEKTSIYAMI: &str = "Управление коллекциями";
pub const UPRAVLENIE_TEGAMI: &str = "Управление тегами";
pub const UTOCHNIT_PRINADLEZHNOST: &str = "Уточнить принадлежность";
pub const UVELICHIT: &str = "Увеличить";
pub const UZHE_OTDEL_NAYA_KHRONOLOGIYA: &str = "Уже отдельная хронология";
pub const UZHE_SVYAZANY: &str = "Уже связаны";
pub const VERNUT_KATEGORIYU_PO_FORMATU: &str = "Вернуть категорию по формату";
pub const VERNUT_SYA_K_PREDYDUSHCHEY_KARTOCHKE: &str = "Вернуться к предыдущей карточке";
pub const VIDEO: &str = "Видео";
pub const VKLYUCHIT_SVETLUYU_TEMU: &str = "Включить светлую тему";
pub const VKLYUCHIT_TYOMNUYU_TEMU: &str = "Включить тёмную тему";
pub const VLOZHENIE: &str = "вложение";
pub const VOSSTANAVLIVAEM: &str = "Восстанавливаем…";
pub const VOSSTANAVLIVAYUTSYA_IZ_ORIGINALOV: &str = "Восстанавливаются из оригиналов";
pub const VOSSTANOVIT: &str = "Восстановить";
pub const VOSSTANOVIT_BIBLIOTEKU_IZ_ETOGO_ARKHIVA: &str =
    "Восстановить библиотеку из этого архива больше не получится.";
pub const VOSSTANOVIT_KOPIYU: &str = "Восстановить копию";
pub const VOSSTANOVIT_ZAMETKU: &str = "Восстановить заметку?";
pub const VOSSTANOVLENIE_BIBLIOTEKI: &str = "Восстановление библиотеки";
pub const VOSSTANOVLENIE_IZ_KORZINY_STANET_NEVOZMOZHNO: &str =
    "Восстановление из корзины станет невозможно.";
pub const VOSSTANOVLENNAYA_KOPIYA: &str = "Восстановленная копия";
pub const VOZVRASHCHENIE: &str = "Возвращение";
pub const VS: &str = "Вс";
pub const VSE: &str = "Все";
pub const VSEGO: &str = "Всего";
pub const VSEGO_SERIY: &str = "Всего серий";
pub const VSE_TEGI: &str = "Все теги";
pub const VT: &str = "Вт";
pub const VVEDITE_KOLICHESTVO_PROSMOTRENNYKH_SERIY: &str = "Введите количество просмотренных серий";
pub const VVEDITE_NAZVANIE: &str = "Введите название";
pub const VVEDITE_TSELOE_CHISLO_SERIY: &str = "Введите целое число серий";
pub const VYBERITE_ODNU_KOLLEKTSIYU_DLYA_ETOY: &str = "Выберите одну коллекцию для этой карточки.";
pub const VYBERITE_PAPKU_DLYA_KHRANENIYA_ZAPISEY: &str = "Выберите папку для хранения записей.";
pub const VYBRANNAYA_KATEGORIYA: &str = "Выбранная категория";
pub const VYBRANNAYA_ZAPIS: &str = "Выбранная запись";
pub const VYBRAT: &str = "Выбрать";
pub const VYBRAT_DATU: &str = "Выбрать дату";
pub const VYBRAT_OBLOZHKU: &str = "Выбрать обложку";
pub const VYKHOD_SEZONA: &str = "Выход сезона";
pub const VYPUSK_SERIALA: &str = "Выпуск сериала";
pub const VYSHE: &str = "Выше";
pub const V_ETU_KARTOCHKU: &str = "В эту карточку";
pub const V_KORZINE: &str = "  ·  в корзине";
pub const V_KORZINU: &str = "В корзину";
pub const V_OTDEL_NUYU_PAPKU: &str = "В отдельную папку";
pub const YANVAR: &str = "Январь";
pub const ZAGRUZHAEM_BIBLIOTEKU: &str = "Загружаем библиотеку…";
pub const COVER_STILL_LOADING: &str = "Обложка ещё загружается. Сохраните карточку после загрузки.";
pub const ZAGRUZHAEM_OBLOZHKU: &str = "Загружаем обложку…";
pub const ZAGRUZKA_BIBLIOTEKI: &str = "Загрузка библиотеки…";
pub const ZAGRUZKA_FOTO: &str = "Загрузка фото…";
pub const ZAKRYT: &str = "Закрыть";
pub const ZAKRYT_POISK: &str = "Закрыть поиск";
pub const ZAKRYT_PROSMOTR: &str = "Закрыть просмотр";
pub const ZAMECHANIE_K_VOSPOMINANIYU: &str = "Замечание к воспоминанию";
pub const ZAMENIT_OBLOZHKU: &str = "Заменить обложку";
pub const ZAMETKA: &str = "Заметка";
pub const ZAMETKA_SOKHRANENA: &str = "Заметка сохранена";
pub const ZAMETKA_SOZDANA: &str = "Заметка создана";
pub const ZAMETKA_UDALENA_I_NAKHODITSYA_V: &str = "Заметка удалена и находится в корзине";
pub const ZAMETKA_UDALENA_OKONCHATEL_NO: &str = "Заметка удалена окончательно";
pub const ZAMETKA_VERNYOTSYA_S_PREZHNIM_NOMEROM: &str =
    "Заметка вернётся с прежним номером и содержимым. Занятые номер и идентификатор сохранятся.";
pub const ZAMETKA_VOSSTANOVLENA: &str = "Заметка восстановлена";
pub const ZAMETKI: &str = "Заметки";
pub const ZAMETKU_I_EYO_VLOZHENIYA_MOZHNO: &str =
    "Заметку и её вложения можно будет восстановить из корзины.";
pub const ZAPISEY_NET: &str = "Записей нет";
pub const ZAPISI: &str = "Записи";
pub const ZAVERSHYON: &str = "Завершён";
pub const ZAVERSHYON_PO_DAVNOSTI: &str = "Завершён · по давности";
pub const ZDES_POYAVYATSYA_VASHI_ZAMETKI: &str = "Здесь появятся ваши заметки";
pub const ZHIRNYY: &str = "Жирный";

pub const ANIMATED_FILM: &str = "Мультфильм";
pub const ANIMATED_SERIES: &str = "Мультсериал";
pub const ANIMATION: &str = "Мультипликация";
pub const ANIME_FILM: &str = "Аниме-фильм";
pub const ANIME_SERIES: &str = "Аниме-сериал";
pub const CHOOSE_ATTACHMENTS: &str = "Выберите фото JPEG, PNG, WebP или видео MP4.";
pub const CHOOSE_COVER_IMAGE: &str = "Выберите изображение для обложки (JPEG, PNG или WebP).";
pub const CHOOSE_EMPTY_LIBRARY_FOLDER: &str = "Выберите пустую папку для новой библиотеки";
pub const COPY: &str = "Копировать";
pub const CUT: &str = "Вырезать";
pub const EDIT_MENU: &str = "Правка";
pub const LIVE_ACTION: &str = "С живыми актёрами";
pub const LIVE_ACTION_FILM: &str = "Игровой фильм";
pub const LIVE_ACTION_SERIES: &str = "Игровой сериал";
pub const OPEN_FINDER_ERROR: &str = "Не удалось открыть папку библиотеки в Finder";
pub const OPEN_LIBRARY_PROMPT: &str = "Открыть библиотеку DreamList";
pub const PASTE: &str = "Вставить";
pub const RATING_ANIMATION: &str = "Рисовка/анимации";
pub const RATING_NARRATIVE: &str = "Повествование";
pub const RATING_PROTAGONIST: &str = "Главный герой";
pub const RATING_STORY: &str = "Лор/сюжет";
pub const REDO: &str = "Повторить";
pub const RELEASE_STATE_UNKNOWN: &str = "Состояние выпуска не указано";
pub const SELECT_ALL: &str = "Выделить всё";
pub const STATUS_DROPPED: &str = "Брошено";
pub const STATUS_PLANNED: &str = "Запланировано";
pub const STATUS_POSTPONED: &str = "Отложено";
pub const STATUS_REWATCHING: &str = "Пересматриваю";
pub const STATUS_WATCHING: &str = "Смотрю";
pub const UNDO: &str = "Отменить";
pub const WORK: &str = "Произведение";

macro_rules! format_label {
    (FORMAT_B [$bytes:expr] $(, $args:expr)* $(,)?) => {
        format!("{bytes} Б" $(, $args)*, bytes = $bytes)
    };
    (FORMAT_CHASTICHNAYA_VYDACHA_ZAGRUZHENO_IZ_ZAPISEY [] $(, $args:expr)* $(,)?) => {
        format!("Частичная выдача · загружено {} из {} записей индекса · {}" $(, $args)*)
    };
    (FORMAT_DLYA_OTKRYTIYA_ETOY_BIBLIOTEKI_NUZHNA [$version:expr] $(, $args:expr)* $(,)?) => {
        format!("Для открытия этой библиотеки нужна DreamList v{version} или новее." $(, $args)*, version = $version)
    };
    (FORMAT_DOBAVLENO_NE_UDALOS_IMPORTIROVAT_N [$count:expr] $(, $args:expr)* $(,)?) => {
        format!("Добавлено: {count}. Не удалось импортировать:\n{}" $(, $args)*, count = $count)
    };
    (FORMAT_DOBAVLENO_VLOZHENIY [$count:expr] $(, $args:expr)* $(,)?) => {
        format!("Добавлено вложений: {count}" $(, $args)*, count = $count)
    };
    (FORMAT_DREAMLIST_FORMAT [] $(, $args:expr)* $(,)?) => {
        format!("{} · DreamList {} · Формат {}.{}" $(, $args)*)
    };
    (FORMAT_FORMAT_BIBLIOTEKI_KINOTEKA [] $(, $args:expr)* $(,)?) => {
        format!("Формат библиотеки {} · Кинотека {}" $(, $args)*)
    };
    (FORMAT_FOTO [$photos:expr] $(, $args:expr)* $(,)?) => {
        format!("{photos} фото" $(, $args)*, photos = $photos)
    };
    (FORMAT_FOTO_I_VIDEO [] $(, $args:expr)* $(,)?) => {
        format!("Фото и видео · {}" $(, $args)*)
    };
    (FORMAT_GRUPPY_NA [$letter:expr] $(, $args:expr)* $(,)?) => {
        format!("Группы на {letter}" $(, $args)*, letter = $letter)
    };
    (FORMAT_INDEKS_PERESTROEN_PROPUSHCHENO_KARTOCHEK [] $(, $args:expr)* $(,)?) => {
        format!("Индекс перестроен. Пропущено карточек: {}.{}{}" $(, $args)*)
    };
    (FORMAT_ISKHODYASHCHIE_SVYAZI_VKHODYASHCHIE_SVYAZI [$label:expr, $outgoing:expr, $incoming:expr] $(, $args:expr)* $(,)?) => {
        format!("{label}. Исходящие связи: {outgoing}. Входящие связи: {incoming}" $(, $args)*, label = $label, outgoing = $outgoing, incoming = $incoming)
    };
    (FORMAT_IZ [] $(, $args:expr)* $(,)?) => {
        format!("  ·  из «{}»" $(, $args)*)
    };
    (FORMAT_IZ_2 [] $(, $args:expr)* $(,)?) => {
        format!("{} {} из {}" $(, $args)*)
    };
    (FORMAT_KARTOCHKA [$number:expr] $(, $args:expr)* $(,)?) => {
        format!("Карточка №{number}" $(, $args)*, number = $number)
    };
    (FORMAT_KARTOCHKA_2 [$number:expr, $title:expr] $(, $args:expr)* $(,)?) => {
        format!("Карточка №{number}, {title}" $(, $args)*, number = $number, title = $title)
    };
    (FORMAT_KARTOCHKA_SOKHRANENA_INDEKS_TREBUET_VOSSTANOVLENIYA [$error:expr] $(, $args:expr)* $(,)?) => {
        format!("Карточка сохранена. Индекс требует восстановления: {error}" $(, $args)*, error = $error)
    };
    (FORMAT_KATEGORIYA_BUDET_SNYATA_S_TAYTLOV [$count:expr] $(, $args:expr)* $(,)?) => {
        format!("Категория будет снята с {count} тайтлов, включая корзину. Тайтлы сохранятся." $(, $args)*, count = $count)
    };
    (FORMAT_KHRONOLOGIYA [] $(, $args:expr)* $(,)?) => {
        format!("Хронология {}/{}" $(, $args)*)
    };
    (FORMAT_KHRONOLOGIYA_2 [] $(, $args:expr)* $(,)?) => {
        format!("Хронология «{}»" $(, $args)*)
    };
    (FORMAT_KINOTEKA [] $(, $args:expr)* $(,)?) => {
        format!("Кинотека · {}" $(, $args)*)
    };
    (FORMAT_KOLLEKTSIY [] $(, $args:expr)* $(,)?) => {
        format!("{} коллекций" $(, $args)*)
    };
    (FORMAT_KROME [$label:expr] $(, $args:expr)* $(,)?) => {
        format!("Кроме «{label}»  ×" $(, $args)*, label = $label)
    };
    (FORMAT_MEDIA [] $(, $args:expr)* $(,)?) => {
        format!("№{} · {} · Медиа: {}" $(, $args)*)
    };
    (FORMAT_MIN [] $(, $args:expr)* $(,)?) => {
        format!("≈ {} мин" $(, $args)*)
    };
    (FORMAT_NAYDENO [$results:expr] $(, $args:expr)* $(,)?) => {
        format!("Найдено: {results}" $(, $args)*, results = $results)
    };
    (FORMAT_NAYDENO_2 [$count:expr] $(, $args:expr)* $(,)?) => {
        format!("Найдено: {count}" $(, $args)*, count = $count)
    };
    (FORMAT_NAYDENO_3 [] $(, $args:expr)* $(,)?) => {
        format!("Найдено: {}" $(, $args)*)
    };
    (FORMAT_NAZNACHENIE_BUDET_SNYATO_S_ZAMETOK [$count:expr] $(, $args:expr)* $(,)?) => {
        format!("Назначение будет снято с {count} заметок, включая корзину. Заметки сохранятся." $(, $args)*, count = $count)
    };
    (FORMAT_OBRABOTANO_IZ [$processed:expr, $total:expr]) => {
        format!("Обработано {} из {}", $processed, $total)
    };
    (FORMAT_NE_UDALOS_OBNOVIT_KORZINU [$error:expr] $(, $args:expr)* $(,)?) => {
        format!("Не удалось обновить корзину: {error}" $(, $args)*, error = $error)
    };
    (FORMAT_NE_UDALOS_OTKRYT [$target:expr, $error:expr] $(, $args:expr)* $(,)?) => {
        format!("Не удалось открыть {target}: {error}" $(, $args)*, target = $target, error = $error)
    };
    (FORMAT_NE_UDALOS_SOKHRANIT_IZMENENIYA_KINOTEKI [$error:expr] $(, $args:expr)* $(,)?) => {
        format!("Не удалось сохранить изменения Кинотеки: {error}" $(, $args)*, error = $error)
    };
    (FORMAT_NE_UDALOS_SOKHRANIT_ZAMETKU [$error:expr] $(, $args:expr)* $(,)?) => {
        format!("Не удалось сохранить заметку: {error}" $(, $args)*, error = $error)
    };
    (FORMAT_NE_UDALOS_ZAGRUZIT_OBLOZHKU [$error:expr] $(, $args:expr)* $(,)?) => {
        format!("Не удалось загрузить обложку: {error}" $(, $args)*, error = $error)
    };
    (FORMAT_OBLOZHKA [$name:expr] $(, $args:expr)* $(,)?) => {
        format!("Обложка · {name}" $(, $args)*, name = $name)
    };
    (FORMAT_OCHISTKA_PRERVANA [$error:expr] $(, $args:expr)* $(,)?) => {
        format!("Очистка прервана: {error}" $(, $args)*, error = $error)
    };
    (FORMAT_OPTIMIZATSIYA_ZAVERSHILAS_S_OSHIBKOY [$error:expr] $(, $args:expr)* $(,)?) => {
        format!("Оптимизация завершилась с ошибкой: {error}" $(, $args)*, error = $error)
    };
    (FORMAT_OTKRYT [] $(, $args:expr)* $(,)?) => {
        format!("Открыть {}" $(, $args)*)
    };
    (FORMAT_PO [] $(, $args:expr)* $(,)?) => {
        format!("По {}" $(, $args)*)
    };
    (FORMAT_POKAZAT_KARTOCHKI_S_TEGOM [$label:expr] $(, $args:expr)* $(,)?) => {
        format!("Показать карточки с тегом «{label}»" $(, $args)*, label = $label)
    };
    (FORMAT_PONADOBITSYA_UTOCHNIT_GRUPPU_DLYA_TAYTLOV [$unresolved:expr] $(, $args:expr)* $(,)?) => {
        format!("Понадобится уточнить группу для {unresolved} тайтлов." $(, $args)*, unresolved = $unresolved)
    };
    (FORMAT_POSLEDNYAYA_ZAPIS [$latest:expr] $(, $args:expr)* $(,)?) => {
        format!("Последняя запись · {latest}" $(, $args)*, latest = $latest)
    };
    (FORMAT_S [] $(, $args:expr)* $(,)?) => {
        format!("С {}" $(, $args)*)
    };
    (FORMAT_SMESHANNOE_VYDELENIE [$label:expr] $(, $args:expr)* $(,)?) => {
        format!("{label} · смешанное выделение" $(, $args)*, label = $label)
    };
    (FORMAT_SNYAT_VYBOR [$label:expr] $(, $args:expr)* $(,)?) => {
        format!("{label}. Снять выбор" $(, $args)*, label = $label)
    };
    (FORMAT_SORTIROVKA_SLEDUYUSHCHIY_KRITERIY [$sort:expr] $(, $args:expr)* $(,)?) => {
        format!("Сортировка: {sort}. Следующий критерий" $(, $args)*, sort = $sort)
    };
    (FORMAT_SVYAZANNAYA_KARTOCHKA [] $(, $args:expr)* $(,)?) => {
        format!("Связанная карточка №{} {}" $(, $args)*)
    };
    (FORMAT_SVYAZAT_S_KARTOCHKOY [$number:expr, $title:expr] $(, $args:expr)* $(,)?) => {
        format!("Связать с карточкой №{number}: {title}" $(, $args)*, number = $number, title = $title)
    };
    (FORMAT_S_2 [] $(, $args:expr)* $(,)?) => {
        format!("≈ {} с" $(, $args)*)
    };
    (FORMAT_TEG [$label:expr] $(, $args:expr)* $(,)?) => {
        format!("{} тег «{label}»" $(, $args)*, label = $label)
    };
    (FORMAT_TEGOV_BEZ_KOLLEKTSIY [$without_collection:expr] $(, $args:expr)* $(,)?) => {
        format!("Тегов · {}    Без коллекций · {without_collection}" $(, $args)*, without_collection = $without_collection)
    };
    (FORMAT_TSEPOCHEK [$count:expr] $(, $args:expr)* $(,)?) => {
        format!("Цепочек: {count}" $(, $args)*, count = $count)
    };
    (FORMAT_UDALENO [] $(, $args:expr)* $(,)?) => {
        format!("Удалено {}" $(, $args)*)
    };
    (FORMAT_VIDEO [$videos:expr] $(, $args:expr)* $(,)?) => {
        format!("Видео · {videos}" $(, $args)*, videos = $videos)
    };
    (FORMAT_VVEDITE_DATU_KAK_25_11 [] $(, $args:expr)* $(,)?) => {
        format!("«{}» — введите дату как 25.11.2026 или укажите год." $(, $args)*)
    };
    (FORMAT_VYBRANO [$label:expr] $(, $args:expr)* $(,)?) => {
        format!("{label}. Выбрано" $(, $args)*, label = $label)
    };
    (FORMAT_V_KORZINE [$title:expr] $(, $args:expr)* $(,)?) => {
        format!("№{} {title} · В корзине" $(, $args)*, title = $title)
    };
    (FORMAT_ZAMETKA [] $(, $args:expr)* $(,)?) => {
        format!("Заметка: {}" $(, $args)*)
    };
    (FORMAT_ZAPISEY_V_KORZINE [] $(, $args:expr)* $(,)?) => {
        format!("Записей в корзине: {}" $(, $args)*)
    };
}
pub(crate) use format_label;

pub const QUALITY_ORIGINAL_BUTTON: &str = "Исходное качество";
pub const QUALITY_FILE: &str = "Качество файла";
pub const QUALITY_IMPORT_LOSSY: &str = "Сжатие с потерями после сохранения";
pub const QUALITY_MORE: &str = "и ещё";
pub const QUALITY_CONFIGURE: &str = "Настроить";
pub const QUALITY_BEFORE: &str = "Сейчас";
pub const QUALITY_AFTER: &str = "После сжатия";
pub const QUALITY_FORECAST_TITLE: &str = "Сжать найденные изображения?";
pub const QUALITY_FOUND: &str = "В библиотеке";
pub const QUALITY_IMAGES_ONE: &str = "изображение";
pub const QUALITY_IMAGES_FEW: &str = "изображения";
pub const QUALITY_IMAGES_MANY: &str = "изображений";
pub const QUALITY_CHOOSE_MODE: &str = "Выберите режим оптимизации.";
pub const QUALITY_LOSS_WARNING: &str =
    "Сжатие с потерями может уменьшить разрешение и чёткость деталей.";
pub const QUALITY_COMPRESS: &str = "Сжать с потерями";
pub const QUALITY_ORIGINAL: &str = "Сохранить исходное качество";
pub const QUALITY_LOSSLESS: &str = "Исходное разрешение · сжатие без потерь";
pub const QUALITY_REVIEW_TITLE: &str = "Качество вложений";
pub const QUALITY_REVIEWED: &str = "Настроено";
pub const QUALITY_OUT_OF: &str = "из";
pub const QUALITY_WITHOUT_LOSS: &str = "без потерь";
pub const QUALITY_NEXT: &str = "Далее";
pub const QUALITY_APPLY_AND_START: &str = "Применить и запустить";
pub const QUALITY_CURRENT: &str = "Текущее вложение";
pub const QUALITY_MODE_COMPACT: &str = "С потерями";
pub const QUALITY_MODE_ORIGINAL: &str = "Исходное";
