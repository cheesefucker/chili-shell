"""Letters of the font. One digit of base 32 is one row of five pixels, from the top of the
capitals. Letters with a tail have one or two rows more."""

LETTERS = {
    "A": "ehhvhhh", "B": "uhhuhhu", "C": "ehggghe", "D": "uhhhhhu", "E": "vgguggv", "F": "vgguggg",
    "G": "ehgnhhf", "H": "hhhvhhh", "I": "e44444e", "J": "72222ic", "K": "hikokih", "L": "ggggggv",
    "M": "hrllhhh", "N": "hhpljhh", "O": "ehhhhhe", "P": "uhhuggg", "Q": "ehhhlid", "R": "uhhukih",
    "S": "fgge11u", "T": "v444444", "U": "hhhhhhe", "V": "hhhhha4", "W": "hhhllla", "X": "hha4ahh",
    "Y": "hha4444", "Z": "v1248gv",
    "a": "00e1fhf", "b": "ggmphhu", "c": "00egghe", "d": "11djhhf", "e": "00ehvge", "f": "698s888",
    "g": "00fhhf1e", "h": "ggmphhh", "i": "40c444e", "j": "2062222ic", "k": "ggikoki", "l": "c44444e",
    "m": "00qllhh", "n": "00mphhh", "o": "00ehhhe", "p": "00uhhugg", "q": "00djhf11", "r": "00mpggg",
    "s": "00fge1u", "t": "88s8896", "u": "00hhhjd", "v": "00hhha4", "w": "00hhlla", "x": "00ha4ah",
    "y": "00hhhf1e", "z": "00v248v",
    "Б": "vgguhhu", "Г": "vgggggg", "Д": "6aaaavh", "Ё": "a0vgugv", "Ж": "lle4ell", "З": "eh161he",
    "И": "hhjlphh", "Й": "a4hjlph", "Л": "f99999h", "П": "vhhhhhh", "У": "hhhf11e", "Ф": "4elle44",
    "Ц": "iiiiiiv1", "Ч": "hhhf111", "Ш": "llllllv", "Щ": "llllllv1", "Ъ": "o88e99e", "Ы": "hhhtllt",
    "Ь": "ggguhhu", "Э": "eh171he", "Ю": "illtlli", "Я": "fhhf59h", "Є": "ehgsghe", "І": "e44444e",
    "Ї": "a0e444e", "Ґ": "1vggggg",
    "б": "1eguhhe", "в": "00uhuhu", "г": "00vgggg", "д": "006aavh", "ё": "a0ehvge", "ж": "00llell",
    "з": "00u1e1u", "и": "00hjlph", "й": "a4hjlph", "к": "00ikoki", "л": "007999h", "м": "00hrlhh",
    "н": "00hhvhh", "п": "00vhhhh", "т": "00v4444", "ф": "04elle44", "ц": "00iiiiv1", "ч": "00hhf11",
    "ш": "00llllv", "щ": "00llllv1", "ъ": "00o8e9e", "ы": "00hhtlt", "ь": "00gguhu", "э": "00u1f1u",
    "ю": "00iltli", "я": "00fhf9h", "є": "00fgsgf", "і": "40c444e", "ї": "a0c444e", "ґ": "01vgggg",
    "0": "ehjlphe", "1": "4c4444e", "2": "eh1248v", "3": "v2421he", "4": "26aiv22", "5": "vgu11he",
    "6": "68guhhe", "7": "v124888", "8": "ehhehhe", "9": "ehhf12c",
    ".": "00000cc", ",": "00000cc48", ":": "0cc0cc0", ";": "0cc0cc48", "-": "000v000", "+": "044v440",
    "/": "01248g0", "\\": "0g84210", "%": "op248j3", "(": "2488842", ")": "8422248", "[": "e88888e",
    "]": "e22222e", "{": "2448442", "}": "8442448", "<": "248g842", ">": "8421248", "=": "00v0v00",
    "*": "04lel40", "#": "aavavaa", "!": "4444404", "?": "eh12404", "_": "000000v", "·": "0004000",
    "'": "4400000", '"': "aa00000", "`": "8400000", "°": "ciic000", "@": "eh1dlle", "|": "4444444",
    "~": "008l200", "→": "042v240", "←": "048v840", "↑": "04el444", "↓": "444le40", "«": "05aka50",
    "»": "0ka5ak0", "^": "4ah0000", "×": "0ha4ah0", "$": "4fke5u4", "&": "8kk8lid", "…": "000000l",
    "•": "00eee00", "€": "69s8s96", "÷": "040v040", "±": "44v440v", "™": "0000000",
}

# Letters that look the same.
SAME = {
    "А": "A", "В": "B", "Е": "E", "К": "K", "М": "M", "Н": "H", "О": "O", "Р": "P", "С": "C", "Т": "T", "Х": "X",
    "а": "a", "е": "e", "о": "o", "р": "p", "с": "c", "у": "y", "х": "x",
    "—": "-", "–": "-", "−": "-", "‐": "-", "’": "'", "‘": "'", "“": '"', "”": '"', "„": '"', "‹": "<", "›": ">",
}
del LETTERS["™"]
