-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("store-question")

window:on("click", "#cancel", function()
    window:close()
end)

window:on("cancel", "*", function()
    window:close()
end)

window:on("submit", "*", function()
    state.set("store-choice.answer", "yes")
end)
