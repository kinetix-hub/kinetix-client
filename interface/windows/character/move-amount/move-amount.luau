-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("move-amount")

window:on("click", "#ok", function()
    game.choose_amount(true)
end)

window:on("click", "#cancel", function()
    game.choose_amount(false)
end)
