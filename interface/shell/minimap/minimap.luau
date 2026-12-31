-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local WAYS = {
    nw = { -1, -1 }, n = { 0, -1 }, ne = { 1, -1 },
    w = { -1, 0 }, c = { 0, 0 }, e = { 1, 0 },
    sw = { -1, 1 }, s = { 0, 1 }, se = { 1, 1 },
}
-- Of the official TibiaMapLayersSlider.qml, in pixels.
local FIRST, BETWEEN, HIGH = 3, 4, 67
local DRAGGED = 10
local LAST = 15
-- The ground: over it a click goes up, and under it down.
local MIDDLE = 7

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
minimap:on("wheel-up", ".world", zoom_in)
minimap:on("wheel-down", ".world", zoom_out)

local function show(floor)
    game.show_floor(math.clamp(floor, 0, LAST))
end

local function floor()
    return state.get("minimap.floor") or MIDDLE
end

minimap:on("wheel-up", ".floors", function()
    show(floor() - 1)
end)

minimap:on("wheel-down", ".floors", function()
    show(floor() + 1)
end)

local start, pointed, is_dragged

state.watch("minimap.pull", function()
    local pull = state.get("minimap.pull")
    if not pull then
        if pointed and not is_dragged then
            show(floor() + math.sign(pointed - MIDDLE))
        end
        start, pointed, is_dragged = nil, nil, false
        return
    end
    start = start or pull
    pointed = math.abs(math.modf((math.clamp(pull.y, 0, HIGH) - FIRST) / BETWEEN))
    local x, y = pull.x - start.x, pull.y - start.y
    is_dragged = is_dragged or math.sqrt(x * x + y * y) >= DRAGGED
    if is_dragged then
        show(pointed)
    end
end)
