-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("loot-analyser")

local function turn(name)
    local path = "layout.analysers." .. name
    state.set(path, not state.get(path))
end

local function is_on(name)
    return state.get("layout.analysers." .. name) == true
end

local function ask(name)
    local target = state.get("layout.analysers." .. name) or 0
    state.set("analyser-target", { name = name, text = string.format("%d", target) })
    ui.window("analyser-target"):open()
end

local function open_menu()
    ui.menu({
        { id = "reset", tr = "analysers.reset" },
        "-",
        { id = "target", tr = "analysers.loot.set-target" },
        { id = "gauge", tr = "analysers.loot.show-gauge", checked = is_on("loot.gauge") },
        { id = "graph", tr = "analysers.loot.show-graph", checked = is_on("loot.graph") },
    }, function(id)
        if id == "reset" then
            game.reset_analyser("loot")
        elseif id == "target" then
            ask("loot.target")
        else
            turn("loot." .. id)
        end
    end)
end

window:on("click", ".menu", open_menu)
window:on("right-click", ".content", open_menu)
