-- Starts chili-shell and binds its keys. Load it from hyprland.lua with require().

local function chili(command)
    return hl.dsp.exec_cmd("chili " .. command)
end

hl.on("hyprland.start", function()
    hl.exec_cmd("chili-shell")
end)

-- BROWSER, EDITOR and TERMINAL, as they were chosen in the settings.
local chosen = io.open(os.getenv("HOME") .. "/.config/environment.d/90-defaultctl.conf")
if chosen then
    for line in chosen:lines() do
        local name, program = line:match('^([%w_]+)="?(.-)"?$')
        if name then
            hl.env(name, program)
        end
    end
    chosen:close()
end

-- Lets a restarted shell take over a screen that it locked before.
hl.config({ misc = { allow_session_lock_restore = true } })

-- Super on its own.
hl.bind("SUPER + SUPER_L", chili("toggle launcher"), { release = true })
hl.bind("SUPER + Tab", chili("toggle overview"))
hl.bind("SUPER + V", chili("toggle clipboard"))
hl.bind("SUPER + period", chili("toggle emoji"))
hl.bind("SUPER + A", chili("toggle control"))
hl.bind("SUPER + D", chili("toggle dashboard"))
hl.bind("SUPER + SHIFT + E", chili("toggle power"))
hl.bind("SUPER + CTRL + L", chili("lock"))
hl.bind("Print", chili("screenshot region"))
hl.bind("SHIFT + Print", chili("screenshot screen"))

hl.bind("XF86MonBrightnessUp", chili("brightness +10"), { repeating = true, locked = true })
hl.bind("XF86MonBrightnessDown", chili("brightness -10"), { repeating = true, locked = true })
hl.bind("XF86AudioRaiseVolume", hl.dsp.exec_cmd("wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+"), { repeating = true, locked = true })
hl.bind("XF86AudioLowerVolume", hl.dsp.exec_cmd("wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-"), { repeating = true, locked = true })
hl.bind("XF86AudioMute", hl.dsp.exec_cmd("wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle"), { locked = true })
hl.bind("XF86AudioMicMute", hl.dsp.exec_cmd("wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle"), { locked = true })
