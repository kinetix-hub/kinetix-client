-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

-- Of the official TibiaMapLayersSlider.qml, in pixels.
local FIRST, BETWEEN, HIGH = 3, 4, 67
local DRAGGED = 4
local LAST = 15
-- The ground: over it a click goes up, and under it down.
local MIDDLE = 7

-- The windows that have one: where the pointer and the floor are, and who shows another floor.
local WINDOWS = {
    minimap = { pull = "minimap.pull", floor = "minimap.floor", show = game.show_floor },
    cyclopedia = {
        pull = "cyclopedia-choice.atlas.pull",
        floor = "cyclopedia.atlas.floor",
        show = function(floor)
            state.set("cyclopedia-choice.atlas.floor", floor)
        end,
    },
}

for name, bar in WINDOWS do
    local window = ui.window(name)

    local function show(floor)
        bar.show(math.clamp(floor, 0, LAST))
    end

    local function floor()
        return state.get(bar.floor) or MIDDLE
    end

    window:on("wheel-up", ".floors", function()
        show(floor() - 1)
    end)

    window:on("wheel-down", ".floors", function()
        show(floor() + 1)
    end)

    local start, pointed, is_dragged

    state.watch(bar.pull, function()
        local pull = state.get(bar.pull)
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
end
