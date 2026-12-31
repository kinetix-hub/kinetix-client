-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("map-mark")

local function agree()
    game.keep_mark(true)
end

local function give_up()
    game.keep_mark(false)
end

window:on("click", "#ok", agree)
window:on("submit", "*", agree)
window:on("click", "#cancel", give_up)
window:on("cancel", "*", give_up)
