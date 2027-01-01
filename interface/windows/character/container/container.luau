-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("container")
local question = ui.window("container-question")

local ORDERS = { "name", "-name", "weight", "-weight", "time", "-time", "amount", "-amount" }

local function path(name)
    return "layout.containers." .. name
end

local function is_on(name)
    return state.get(path(name)) == true
end

local waiting = nil

-- What reaches the containers inside of others is only done after a question.
local function ask(kind, run)
    if is_on(kind .. "-silent") then
        run()
        return
    end
    waiting = run
    state.set("container-question", { kind = kind, silent = false })
    question:open()
end

local function sort(number, order)
    -- Who chooses an order does not keep things where they were left.
    state.set(path("manual"), false)
    local nested = is_on("nested")
    local function run()
        game.sort_container(number, order, is_on("containers-first"), nested)
    end
    if nested then
        ask("sort", run)
    else
        run()
    end
end

local function distribute(number)
    local nested = is_on("move-nested")
    local function run()
        game.distribute_container(number, nested)
    end
    if nested then
        ask("move", run)
    else
        run()
    end
end

local function toggle(entries, name)
    table.insert(entries, { id = "toggle:" .. name, tr = "container.menu." .. name, checked = is_on(name) })
end

local function entries_of(container)
    local entries = {}
    local function separate()
        if #entries > 0 then
            table.insert(entries, "-")
        end
    end
    for _, filter in container.filters do
        table.insert(entries, { id = "filter:" .. filter.id, text = filter.text, checked = filter.id == container.filter })
    end
    if container["can-sort"] then
        separate()
        for _, order in ORDERS do
            local name = order:gsub("^-", "")
            local text = "container.menu.by-" .. name .. (name == order and "" or "-backwards")
            table.insert(entries, { id = "sort:" .. order, tr = text })
        end
        separate()
        toggle(entries, "containers-first")
        toggle(entries, "nested")
        toggle(entries, "manual")
    end
    if container["can-distribute"] then
        separate()
        table.insert(entries, { id = "distribute:", tr = "container.menu.distribute" })
        toggle(entries, "move-nested")
    end
    return entries
end

window:on("click", ".menu", function(event)
    local container = event.item
    ui.menu(entries_of(container), function(id)
        local action, value = id:match("^(%a+):(.*)$")
        if action == "toggle" then
            state.set(path(value), not is_on(value))
        elseif action == "filter" then
            game.filter_container(container.number, tonumber(value))
        elseif action == "sort" then
            sort(container.number, value)
        elseif action == "distribute" then
            distribute(container.number)
        end
    end)
end)

window:on("click", ".search", game.open_search)

window:on("click", ".up", function(event)
    game.open_parent(event.item.number)
end)

window:on("click", ".before", function(event)
    game.turn_page(event.item.number, event.item.page - 1)
end)

window:on("click", ".after", function(event)
    game.turn_page(event.item.number, event.item.page + 1)
end)

local function answer(agrees)
    local run = waiting
    waiting = nil
    question:close()
    if state.get("container-question.kind") == "stow" then
        if agrees and state.get("container-question.silent") then
            state.set(path("stow-silent"), true)
        end
        game.answer_stow(agrees)
        return
    end
    if agrees and run then
        if state.get("container-question.silent") then
            state.set(path(state.get("container-question.kind") .. "-silent"), true)
        end
        run()
    end
end

question:on("click", "#yes", function()
    answer(true)
end)

question:on("click", "#no", function()
    answer(false)
end)

-- Enter and Escape answer too, as in the questions of the official client.
question:on("submit", "*", function()
    answer(true)
end)

question:on("cancel", "*", function()
    answer(false)
end)
