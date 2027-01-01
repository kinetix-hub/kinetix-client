-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("paper")

local function close()
    window:close()
end

window:on("click", "#ok", function()
    game.write_text()
end)
window:on("click", "#cancel", close)
window:on("click", "#close", close)
-- Enter only ends a text that is not being written.
window:on("submit", "*", close)
window:on("cancel", "*", close)
