-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("soulseals-question")

local function close()
    window:close()
end

window:on("click", "#cancel", close)
window:on("cancel", "*", close)

window:on("submit", "*", function()
    state.set("soulseals-choice.agreed", true)
end)
