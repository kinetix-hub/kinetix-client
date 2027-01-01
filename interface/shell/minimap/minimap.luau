-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local WAYS = {
    nw = { -1, -1 }, n = { 0, -1 }, ne = { 1, -1 },
    w = { -1, 0 }, c = { 0, 0 }, e = { 1, 0 },
    sw = { -1, 1 }, s = { 0, 1 }, se = { 1, 1 },
}

local minimap = ui.window("minimap")

for name, way in WAYS do
    minimap:on("click", "." .. name, function()
        game.scroll_map(way[1], way[2])
    end)
end

local function zoom_in()
    game.zoom_map(1)
end

local function zoom_out()
    game.zoom_map(-1)
end

minimap:on("click", ".zoom-in", zoom_in)
minimap:on("click", ".zoom-out", zoom_out)
minimap:on("click", ".cyclopedia", function()
    state.set("cyclopedia-choice.map", true)
end)
minimap:on("wheel-up", ".world", zoom_in)
minimap:on("wheel-down", ".world", zoom_out)
