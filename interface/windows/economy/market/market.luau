-- Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
-- SPDX-License-Identifier: GPL-3.0-only

local window = ui.window("market")

-- From the other pages it goes back to the offers, and from there it closes.
local function back()
    if state.get("market-choice.page") == "offers" then
        window:close()
    else
        state.set("market-choice.page", "offers")
    end
end

window:on("click", ".back", back)
window:on("cancel", "*", back)
window:on("click", "get-coins", function()
    client.open_link("get-coins")
end)
window:on("click", ".make", game.make_offer)
window:on("click", ".accept-sell", game.accept_sell_offer)
window:on("click", ".accept-buy", game.accept_buy_offer)
window:on("click", ".cancel-sell", game.cancel_sell_offer)
window:on("click", ".cancel-buy", game.cancel_buy_offer)
