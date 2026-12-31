-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local MODES = { "dove", "white-hand", "yellow-hand", "red-fist" }

local inventory = ui.window("inventory")

inventory:on("click", "#stop", game.stop)

inventory:on("click", ".stand", function()
    game.chase(false)
end)

inventory:on("click", ".chase", function()
    game.chase(true)
end)

inventory:on("click", ".secure", function()
    game.fight_safely(not state.get("fight.secure"))
end)

for _, mode in MODES do
    inventory:on("click", "." .. mode, function()
        game.fight_as(mode)
    end)
end

-- Without the buttons to choose another way, the character only defends itself.
state.watch("layout.fight.expert", function()
    if not state.get("layout.fight.expert") and state.get("client.playing") then
        game.fight_as("dove")
    end
end)

inventory:on("click", ".blessings", game.show_blessings)
