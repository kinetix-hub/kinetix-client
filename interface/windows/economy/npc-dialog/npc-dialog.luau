-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("npc-dialog")
local warning = ui.window("trade-warning")

-- From this amount on, the player is asked first.
local MANY = 100
local WHEEL = 100

local function say(text)
    if string.find(text, "%S") then
        chat.say_to_npcs(text)
    end
end

window:on("submit", ".saying", function()
    local mode = state.get("chat-input.mode")
    if mode == "off" then
        -- Only for one text.
        state.set("chat-input.mode", "temporary")
        return
    end
    say(state.get("npc-input.text"))
    state.set("npc-input.text", "")
    if mode == "temporary" then
        state.set("chat-input.mode", "off")
    end
end)

window:on("cancel", "*", function()
    if state.get("chat-input.mode") == "temporary" then
        state.set("chat-input.mode", "off")
    else
        game.leave_npcs()
    end
end)

window:on("click", ".mode", function()
    state.set("chat-input.mode", if state.get("chat-input.mode") == "on" then "off" else "on")
end)

window:on("click", ".word", function(event)
    say(event.item.text)
end)

window:on("click", ".said", function(event)
    if event.word then
        say(event.word)
    end
end)

local function option(name)
    return state.get("layout.shop." .. name)
end

local function open_menu(ware)
    local side = state.get("shop.side")
    local order = side .. "-order"
    local entries = {}
    if ware then
        table.insert(entries, { id = "look", tr = "shop.menu.look" })
        table.insert(entries, { id = "inspect", tr = "context-menu.inspect" })
        table.insert(entries, "-")
    end
    for _, name in if side == "buy" then { "name", "price", "weight" } else { "name", "price", "amount" } do
        table.insert(entries, { id = "order:" .. name, tr = "shop.menu.by-" .. name, checked = option(order) == name })
    end
    table.insert(entries, "-")
    local function add(name)
        table.insert(entries, { id = "turn:" .. name, tr = "shop.menu." .. name, checked = option(name) == true })
    end
    if side == "sell" then
        add("sells-worn")
    else
        if state.get("shop.is-gold") then
            add("in-bags")
        end
        add("ignores-capacity")
    end
    table.insert(entries, "-")
    add("searches")
    add("quiet")
    ui.menu(entries, function(id)
        local action, value = id:match("^(%a+):?(.*)$")
        if action == "look" then
            game.look_in_shop(ware.number, ware.fluid)
        elseif action == "inspect" then
            game.inspect_in_shop(ware.number, ware.fluid)
        elseif action == "order" then
            state.set("layout.shop." .. order, value)
        else
            state.set("layout.shop." .. value, not option(value))
            if value == "searches" then
                state.set("trade.search", "")
            end
        end
    end)
end

window:on("click", ".settings", function()
    open_menu(nil)
end)

window:on("right-click", ".ware", function(event)
    open_menu(event.item)
end)

window:on("click", ".chosen", function()
    local chosen = state.get("shop.chosen")
    if chosen then
        game.look_in_shop(chosen.number, chosen.fluid)
    end
end)

window:on("right-click", ".chosen", function()
    open_menu(state.get("shop.chosen"))
end)

local function turn(by)
    state.set("trade.place", math.clamp((state.get("trade.place") or 0) + by, 0, 1000))
end

window:on("wheel-up", ".how-many", function()
    turn(WHEEL)
end)

window:on("wheel-down", ".how-many", function()
    turn(-WHEEL)
end)

local function deal(asked)
    if asked.side == "sell" then
        game.sell(asked.number, asked.amount, { fluid = asked.fluid, keeps_worn = not option("sells-worn") })
    else
        game.buy(asked.number, asked.amount, {
            fluid = asked.fluid,
            ignores_capacity = option("ignores-capacity"),
            in_bags = state.get("shop.is-gold") and option("in-bags"),
        })
    end
end

window:on("click", ".go", function()
    local chosen, amount = state.get("shop.chosen"), state.get("trade.amount") or 0
    if not chosen or amount < 1 then
        return
    end
    local asked = {
        side = state.get("shop.side"),
        number = chosen.number,
        fluid = chosen.fluid,
        name = chosen.name,
        amount = amount,
    }
    if amount > MANY and not option("quiet") then
        asked.quiet = false
        state.set("trade-warning", asked)
        warning:open()
    else
        deal(asked)
    end
end)

local function answer(agrees)
    local asked = state.get("trade-warning")
    warning:close()
    if agrees and asked then
        state.set("layout.shop.quiet", asked.quiet == true)
        deal(asked)
    end
end

warning:on("click", ".yes", function()
    answer(true)
end)
warning:on("submit", "*", function()
    answer(true)
end)
warning:on("click", ".no", function()
    answer(false)
end)
warning:on("cancel", "*", function()
    answer(false)
end)
