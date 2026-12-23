-- The compositor of the login screen, started by chili-greeter. Nothing here starts programs of a user:
-- there are no binds but those of the brightness.

-- The keyboard and the screens of the user, as the shell has told them. Only words that look right are taken.
local input = { numlock_by_default = false, touchpad = { tap_to_click = true } }
local known = { kb_layout = true, kb_variant = true, kb_options = true, kb_model = true }

hl.monitor({ output = "", mode = "preferred", position = "auto", scale = "auto" })

local given = io.open((os.getenv("CHILI_GREETER_HOME") or "/var/lib/chili-greeter") .. "/chili-shell/input")
if given then
    for line in given:lines() do
        local name, words = line:match("^([%l_]+)=([%w_:,%-%(%)]*)$")
        if name and known[name] then
            input[name] = words
        end
        local output, mode, place, scale = line:match("^monitor=([%w%-]+) (%d+x%d+@[%d.]+) (%-?%d+x%-?%d+) ([%d.]+)$")
        if output then
            hl.monitor({ output = output, mode = mode, position = place, scale = tonumber(scale) })
        end
    end
    given:close()
end

hl.config({
    input = input,
    animations = { enabled = false },
    decoration = { rounding = 0, blur = { enabled = false }, shadow = { enabled = false } },
    general = { border_size = 0, gaps_in = 0, gaps_out = 0 },
    misc = {
        disable_hyprland_logo = true,
        disable_splash_rendering = true,
        disable_watchdog_warning = true,
        force_default_wallpaper = 0,
        background_color = 0x000000,
    },
    ecosystem = { no_update_news = true, no_donation_nag = true },
    xwayland = { enabled = false },
})

hl.bind("XF86MonBrightnessUp", hl.dsp.exec_cmd("chili brightness +10"), { repeating = true, locked = true })
hl.bind("XF86MonBrightnessDown", hl.dsp.exec_cmd("chili brightness -10"), { repeating = true, locked = true })

hl.on("hyprland.start", function()
    hl.exec_cmd(os.getenv("CHILI_GREETER_SCREEN"))
end)
