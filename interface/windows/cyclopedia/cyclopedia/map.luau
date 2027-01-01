-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local PAGE = "cyclopedia-choice.atlas."

local WAYS = {
    nw = { -1, -1 }, n = { 0, -1 }, ne = { 1, -1 },
    w = { -1, 0 }, c = { 0, 0 }, e = { 1, 0 },
    sw = { -1, 1 }, s = { 0, 1 }, se = { 1, 1 },
}

local window = ui.window("cyclopedia")

for name, way in WAYS do
    window:on("click", "compass ." .. name, function()
        state.set(PAGE .. "way", { x = way[1], y = way[2] })
    end)
end

-- Many that come before the next picture count together.
local function add(name, steps)
    state.set(PAGE .. name, (state.get(PAGE .. name) or 0) + steps)
end

window:on("click", ".zoom-in", function()
    add("zoom", 1)
end)

window:on("click", ".zoom-out", function()
    add("zoom", -1)
end)

-- Around the pointer, and not around the middle.
window:on("wheel-up", ".atlas", function(event)
    add(if event.shift then "floors" else "wheel", if event.shift then -1 else 1)
end)

window:on("wheel-down", ".atlas", function(event)
    add(if event.shift then "floors" else "wheel", if event.shift then 1 else -1)
end)
