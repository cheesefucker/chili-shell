-- The picture and the sound of the screen of another computer, each in a player of its own.
local name = os.getenv("CHILI_VIEW")

if not name then
    -- The sound plays what has just come, and is never late for long.
    local late = 0
    local rests = 0
    mp.add_periodic_timer(0.2, function()
        local waits = mp.get_property_number("demuxer-cache-duration", 0)
        late = waits > 0.12 and late + 1 or 0
        -- So much is not caught up with: what waits is left out.
        if waits > 1.5 and mp.get_time() > rests then
            rests = mp.get_time() + 4
            mp.command("drop-buffers")
            return
        end
        local speed = 1
        if waits > 0.6 then
            speed = 1.5
        elseif late >= 3 then
            speed = 1.1
        end
        if mp.get_property_number("speed", 1) ~= speed then
            mp.set_property_number("speed", speed)
        end
    end)
    return
end

local function quit()
    mp.command("quit")
end
for _, key in ipairs({ "CLOSE_WIN", "q", "ESC" }) do
    mp.add_forced_key_binding(key, "close-" .. key, quit)
end
mp.add_forced_key_binding("f", "whole", function()
    mp.command("cycle fullscreen")
end)

-- The menu: how the screen is seen. A choice opens the window anew with it.
local chosen = {}
for word in (os.getenv("CHILI_STREAM") or ""):gmatch("%S+") do
    chosen[#chosen + 1] = word
end
local rows = {
    { title = "Frames", key = "--frames", { "30", "30" }, { "60", "60" }, { "120", "120" } },
    { title = "Quality", key = "--quality", { "low", "Low" }, { "medium", "Medium" }, { "high", "High" } },
    { title = "Sound", key = "--sound", { "here", "Here" }, { "there", "There" }, { "both", "Both" } },
    { title = "Screen", key = "--screen", { "same", "Same" }, { "second", "Second" }, { "only", "Only" } },
}
local overlay = mp.create_osd_overlay("ass-events")
local open = false
local row = 1
local at = {}
local cells = {}
local drawn
for i, one in ipairs(rows) do
    at[i] = 1
    for k, choice in ipairs(one) do
        if choice[1] == chosen[i] then
            at[i] = k
        end
    end
end

-- Lengths are parts of a screen that is 720 tall.
local WIDE, TALL, LINE, FIRST, CELL = 620, 340, 54, 170, 140

local function box(x, y, w, h, fill, alpha)
    return string.format("{\\an7\\pos(%d,%d)\\bord0\\shad0\\1c&H%s&\\1a&H%s&\\p1}m 0 0 l %d 0 %d %d 0 %d{\\p0}", x, y, fill, alpha, w, w, h, h)
end

local function words(x, y, align, size, color, text)
    return string.format("{\\an%d\\pos(%d,%d)\\bord0\\shad0\\fs%d\\1c&H%s&}%s", align, x, y, size, color, text)
end

local function draw()
    cells = {}
    if not open then
        overlay:remove()
        return
    end
    local w, h = mp.get_osd_size()
    if not h or h == 0 then
        return
    end
    overlay.res_y = 720
    overlay.res_x = math.floor(720 * w / h)
    local left, top = (overlay.res_x - WIDE) / 2, (720 - TALL) / 2
    local out = { box(left, top, WIDE, TALL, "141414", "18"), words(left + 24, top + 18, 7, 26, "FFFFFF", "Screen of " .. name:gsub("[{}\\]", "")) }
    for i, one in ipairs(rows) do
        local y = top + 64 + (i - 1) * LINE
        out[#out + 1] = words(left + 24, y + 21, 4, 24, i == row and "FFFFFF" or "9A9A9A", one.title)
        for k, choice in ipairs(one) do
            local x = left + FIRST + (k - 1) * (CELL + 6)
            local on = at[i] == k
            out[#out + 1] = box(x, y, CELL, 42, on and "FFFFFF" or (i == row and "4A4A4A" or "303030"), "00")
            out[#out + 1] = words(x + CELL / 2, y + 21, 5, 23, on and "141414" or "FFFFFF", choice[2])
            cells[#cells + 1] = { x, y, CELL, 42, i, k }
        end
    end
    out[#out + 1] = words(left + 24, top + TALL - 34, 7, 19, "9A9A9A", "Arrows and Enter, or a click. Here is this computer, There the other one")
    overlay.data = table.concat(out, "\n")
    overlay:update()
end

local function apply()
    local args = { "chili", "view" }
    local changed = false
    for i, one in ipairs(rows) do
        local choice = one[at[i]][1]
        if choice ~= chosen[i] then
            changed = true
            args[#args + 1] = one.key
            args[#args + 1] = choice
        end
    end
    if changed then
        mp.commandv("run", unpack(args))
    end
end

local menu
local keys = {
    UP = function() row = (row - 2) % #rows + 1 end,
    DOWN = function() row = row % #rows + 1 end,
    LEFT = function() at[row] = math.max(at[row] - 1, 1) end,
    RIGHT = function() at[row] = math.min(at[row] + 1, #rows[row]) end,
    ENTER = function() menu(false) apply() end,
    ESC = function() menu(false) end,
}

menu = function(on)
    if on == open then
        return
    end
    open = on
    for key, act in pairs(keys) do
        if on then
            mp.add_forced_key_binding(key, "menu-" .. key, function()
                act()
                draw()
            end, { repeatable = true })
        else
            mp.remove_key_binding("menu-" .. key)
        end
    end
    draw()
end

local function toggle()
    menu(not open)
end
mp.add_forced_key_binding("m", "menu", toggle)
mp.add_forced_key_binding("MBTN_RIGHT", "menu-click", toggle)
mp.observe_property("osd-dimensions", "native", function()
    if open then
        draw()
    end
end)

-- A click brings the hands there again, or chooses in the menu.
mp.add_forced_key_binding("MBTN_LEFT", "hands", function()
    if not open then
        mp.commandv("run", "chili", "control", "--to", name)
        return
    end
    local x, y = mp.get_mouse_pos()
    local _, h = mp.get_osd_size()
    x, y = x * 720 / h, y * 720 / h
    for _, c in ipairs(cells) do
        if x >= c[1] and x < c[1] + c[3] and y >= c[2] and y < c[2] + c[4] then
            row, at[c[5]] = c[5], c[6]
            menu(false)
            apply()
            return
        end
    end
    menu(false)
end)
