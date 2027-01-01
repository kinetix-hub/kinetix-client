-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

-- The pages with a map, which have the same buttons.
local PAGES = { map = "cyclopedia-choice.atlas.", houses = "cyclopedia-choice.home." }

local function page()
    return PAGES[state.get("cyclopedia-choice.tab")] or PAGES.map
end

local WAYS = {
    nw = { -1, -1 }, n = { 0, -1 }, ne = { 1, -1 },
    w = { -1, 0 }, c = { 0, 0 }, e = { 1, 0 },
    sw = { -1, 1 }, s = { 0, 1 }, se = { 1, 1 },
}

local window = ui.window("cyclopedia")

for name, way in WAYS do
    window:on("click", "compass ." .. name, function()
        state.set(page() .. "way", { x = way[1], y = way[2] })
    end)
end

-- Many that come before the next picture count together.
local function add(name, steps)
    local path = page() .. name
    state.set(path, (state.get(path) or 0) + steps)
end

window:on("click", ".zoom-in", function()
    add("zoom", 1)
end)

window:on("click", ".zoom-out", function()
    add("zoom", -1)
end)

-- Around the pointer, and not around the middle.
for _, map in { ".atlas", ".house-picture" } do
    window:on("wheel-up", map, function(event)
        add(if event.shift then "floors" else "wheel", if event.shift then -1 else 1)
    end)

    window:on("wheel-down", map, function(event)
        add(if event.shift then "floors" else "wheel", if event.shift then 1 else -1)
    end)
end
