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
-- A click brings the hands there again.
mp.add_forced_key_binding("MBTN_LEFT", "hands", function()
    mp.commandv("run", "chili", "control", "--to", name)
end)
