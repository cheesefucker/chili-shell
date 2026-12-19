pragma Singleton

import QtQuick
import Quickshell

// English texts are the keys. Anything missing from the table stays in English.
Singleton {
    id: root

    readonly property var locale: Daemon.language ? Qt.locale(Daemon.language) : Qt.locale()
    readonly property bool russian: locale.name.startsWith("ru")

    function t(text: string): string {
        return russian ? ru[text] ?? text : text;
    }

    // Picks the form for a number: one, few and many in Russian, one and other in English.
    function count(number: int, english: var, russianForms: var): string {
        if (!russian)
            return `${number} ${english[number === 1 ? 0 : 1]}`;
        const tail = number % 100;
        const form = tail > 10 && tail < 20 ? 2 : number % 10 === 1 ? 0 : number % 10 > 1 && number % 10 < 5 ? 1 : 2;
        return `${number} ${russianForms[form]}`;
    }

    readonly property var ru: ({
            "All": "Всё",
            "Apps": "Приложения",
            "Projects": "Проекты",
            "Music": "Музыка",
            "Artist": "Исполнитель",
            "Clipboard": "Буфер",
            "Emoji": "Эмодзи",
            "Commands": "Команды",
            "Search": "Поиск",
            "Apps, projects, commands": "Приложения, проекты, команды",
            "Run command": "Выполнить команду",
            "Copy the result": "Скопировать результат",
            "Nothing found": "Ничего не найдено",
            "Open": "Открыть",
            "Open set": "Открыть набор",
            "clean": "чисто",
            "Wi-Fi": "Wi-Fi",
            "Bluetooth": "Bluetooth",
            "On": "Включён",
            "Off": "Выключен",
            "Not connected": "Нет подключения",
            "Connected": "Подключено",
            "Disconnected": "Отключено",
            "Connecting": "Подключение",
            "Wired": "Кабель",
            "Auto-rotate": "Автоповорот",
            "Locked": "Закреплён",
            "Like a tablet": "Как планшет",
            "Keyboard": "Клавиатура",
            "Shown": "На экране",
            "Hidden": "Скрыта",
            "Tablet mode": "Режим планшета",
            "Forced": "Вручную",
            "Auto": "Авто",
            "Night light": "Ночной свет",
            "Power": "Питание",
            "Power saver": "Экономия",
            "Balanced": "Баланс",
            "Performance": "Скорость",
            "Recording": "Запись экрана",
            "Stop": "Остановить",
            "Whole screen": "Весь экран",
            "Password": "Пароль",
            "Connect": "Подключить",
            "Wrong password?": "Неверный пароль?",
            "No networks nearby": "Сетей рядом нет",
            "No devices nearby": "Устройств рядом нет",
            "Paired": "Сопряжено",
            "Screenshot": "Снимок экрана",
            "Part of screen": "Часть экрана",
            "Draw on screen": "Весь экран",
            "Note": "Заметка",
            "Models": "Модели",
            "No models": "Моделей нет",
            "No model loaded": "Модель не загружена",
            "Stopped": "Остановлено",
            "Context": "Контекст",
            "t/s": "т/с",
            "Notifications": "Уведомления",
            "No notifications": "Уведомлений нет",
            "Clear": "Очистить",
            "Reply": "Ответить",
            "Do not disturb": "Не беспокоить",
            "Keep awake": "Не засыпать",
            "Lock": "Блокировка",
            "Sleep": "Сон",
            "Log out": "Выйти",
            "Restart": "Перезагрузка",
            "Shut down": "Выключение",
            "Once more": "Ещё раз",
            "Caps Lock is on": "Включён Caps Lock",
            "Error": "Ошибка",
            "Microphone": "Микрофон",
            "Sound output": "Вывод звука",
            "Charger connected": "Зарядка подключена",
            "On battery": "От батареи",
            "Battery is low": "Батарея садится",
            "Started": "Началась",
            "Finished": "Закончена",
            "Wrong password": "Неверный пароль",
            "Cannot check the password": "Не удалось проверить пароль",
            "Cancel": "Отмена",
            "Allow": "Разрешить",
            "Nothing is playing": "Ничего не играет"
        })
}
