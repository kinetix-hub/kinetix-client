-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("impact-analyser")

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
    local function switch(name)
        return { id = name, tr = "analysers.impact.show-" .. name, checked = is_on("impact." .. name) }
    end
    ui.menu({
        { id = "reset", tr = "analysers.reset" },
        { id = "forget", tr = "analysers.impact.forget" },
        "-",
        switch("damage-gauge"),
        switch("healing-gauge"),
        switch("damage-graph"),
        switch("healing-graph"),
        "-",
        { id = "damage-target", tr = "analysers.impact.set-damage-target" },
        { id = "healing-target", tr = "analysers.impact.set-healing-target" },
        "-",
        switch("kinds"),
        "-",
        { id = "session", tr = if is_on("impact.session") then "analysers.show-recent" else "analysers.show-session" },
    }, function(id)
        if id == "reset" then
            game.reset_analyser("impact")
        elseif id == "forget" then
            game.forget_records()
        elseif id == "damage-target" or id == "healing-target" then
            ask("impact." .. id)
        else
            turn("impact." .. id)
        end
    end)
end

window:on("click", ".menu", open_menu)
window:on("right-click", ".content", open_menu)
