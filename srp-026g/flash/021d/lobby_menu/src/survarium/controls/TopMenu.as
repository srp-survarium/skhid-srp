package survarium.controls
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.IndexEvent;
   import survarium.constants.InventoryTab;
   import survarium.data.LocalizationData;
   import survarium.rooms.HomeRooms;
   import survarium.rooms.RoomsLook;
   import survarium.rooms.RoomsWindow;

   // 0.21d has six real tabs. The game's Shop and Missions destinations
   // use the equipment header and faction panel respectively.
   public class TopMenu extends UIComponent
   {
      public const CHAR_INDEX:int = 0;
      public const INV_INDEX:int = 1;
      public const BOTS_INDEX:int = 2;
      public const MAP_INDEX:int = 3;
      public const CLAN_INDEX:int = 4;
      public const RANK_INDEX:int = 5;
      public const QUESTS_INDEX:int = 6;
      public const SHOP_INDEX:int = 7;

      public var tabPage:ButtonBar;
      public var faction:MovieClip;
      public var equipment:EquipmentHeader;

      private var scene:MovieClip;
      private var current:UIWindow;
      private var page:int = -1;
      private var disabled:Object = {};
      private var locked:Boolean;
      private var roomTitle:String;

      public function TopMenu()
      {
         super();
         RoomsWindow.topMenu = this;
         LocalizationData.addCallback(fill,"character");
      }

      override protected function configUI() : void
      {
         super.configUI();
         scene = parent.parent as MovieClip;
         scene.shop_list.visible = scene.charWindow.visible = false;
         scene.inventory_list.visible = scene.ranking.visible = false;
         tabPage.addEventListener(IndexEvent.INDEX_CHANGE,chosen);
         equipment = new EquipmentHeader(scene.inventory_list,this);
         equipment.silver = scene.statusPanel.silver;
         updateLocks();
      }

      private function fill(text:String) : void
      {
         tabPage.dataProvider = new DataProvider([
            {name:text,icon:1},
            {name:LocalizationData.getName("inventory_label"),icon:2},
            {name:LocalizationData.getName("st_srp_rooms_bot_tab"),icon:3},
            {name:roomTitle ? roomTitle : LocalizationData.getName("st_srp_rooms_servers"),icon:5},
            {name:LocalizationData.getName("clan"),icon:4},
            {name:LocalizationData.getName("st_srp_players_title"),icon:6}
         ]);
         updateLocks();
         if(RoomsWindow.me) RoomsWindow.me.retitle();
      }

      public function get inventoryTab() : MovieClip { return getRenderer(INV_INDEX); }
      public function get skillsTab() : MovieClip { return getRenderer(CHAR_INDEX); }
      public function get questsTab() : MovieClip { return faction; }
      public function getRenderer(index:int) : MovieClip { return tabPage.getButtonAt(index); }
      public function getActiveWindow() : int { return page; }
      public function inventoryLocked() : Boolean { return locked || disabled[INV_INDEX]; }
      public function setActiveFaction(id:int) : void {}

      public function lockIndex(index:int, value:Boolean) : void
      {
         disabled[index] = value;
         updateLocks();
      }

      public function lockInventory(value:Boolean) : void
      {
         locked = value;
         updateLocks();
         if(value && (page == INV_INDEX || page == SHOP_INDEX || page == CHAR_INDEX))
            selectActiveWindow(-1);
      }

      private function available(index:int) : Boolean
      {
         if(disabled[index]) return false;
         if(index == MAP_INDEX || index == BOTS_INDEX)
            return !disabled[CLAN_INDEX] && (index == MAP_INDEX || HomeRooms.available(RoomsWindow.me));
         return !(locked && (index == INV_INDEX || index == SHOP_INDEX || index == CHAR_INDEX));
      }

      private function updateLocks() : void
      {
         if(faction)
         {
            faction.mouseEnabled = available(QUESTS_INDEX);
            faction.alpha = faction.mouseEnabled ? 1 : 0.55;
         }
         if(equipment) equipment.refresh(page,available(INV_INDEX),available(SHOP_INDEX));
         if(!tabPage.dataProvider || !tabPage.dataProvider.length) return;
         for(var i:int = 0; i < tabPage.dataProvider.length; i++)
            tabPage.dataProvider[i].enabled = available(i);
         tabPage.dataProvider.invalidate();
      }

      private function chosen(e:IndexEvent) : void
      {
         if(e.target == tabPage) selectActiveWindow(tabPage.selectedIndex);
      }

      public function selectActiveWindow(index:int, byUser:Boolean = true) : void
      {
         if(!available(index)) return;
         if(index == BOTS_INDEX)
         {
            HomeRooms.create(RoomsWindow.me);
            // The form belongs to Rooms even when opened from its own list.
            if(page == MAP_INDEX) tabPage.selectedIndex = MAP_INDEX;
            return;
         }
         if(index == page) return;
         page = index;
         if(faction) faction.refreshSelection();
         // Updating the visual selection dispatches INDEX_CHANGE synchronously.
         tabPage.removeEventListener(IndexEvent.INDEX_CHANGE,chosen);
         tabPage.selectedIndex = index == SHOP_INDEX ? INV_INDEX : index == QUESTS_INDEX ? -1 : index;
         tabPage.addEventListener(IndexEvent.INDEX_CHANGE,chosen);
         if(MainScene.activePop && MainScene.activePop.closePopup) MainScene.activePop.closePopup();
         var gear:Boolean = index == INV_INDEX || index == SHOP_INDEX;
         if(current)
         {
            current.removeEventListener(Event.CLOSE,closed);
            if(current.visible) current.closeWindow();
            current = null;
            MainScene.activeWindow = null;
         }
         if(RoomsWindow.me) RoomsWindow.me.tabChosen(index == MAP_INDEX);
         if(gear)
         {
            var list:InventoryList = scene.inventory_list;
            list.mainTabBar.selectedIndex = index == SHOP_INDEX ? InventoryTab.SHOP : InventoryTab.INVENTORY;
            list.toggleShopMode(index == SHOP_INDEX);
            equipment.refresh(index,available(INV_INDEX),available(SHOP_INDEX));
            current = list;
         }
         else if(index == CHAR_INDEX) current = scene.charWindow;
         else if(index == QUESTS_INDEX) current = scene.questWindow;
         else if(index == RANK_INDEX) current = scene.ranking;
         else if(index == CLAN_INDEX) current = scene.clanWindow;
         if(!current) return;
         if(index == QUESTS_INDEX || index == RANK_INDEX || index == CLAN_INDEX)
            Object(current).onActivate();
         MainScene.activeWindow = current;
         var results:MovieClip = scene.victory_screen;
         if(results && results.parent == scene)
            scene.addChildAt(current,Math.max(0,scene.getChildIndex(results)-1));
         else scene.addChild(current);
         current.activate(true,byUser);
         current.addEventListener(Event.CLOSE,closed);
      }

      private function closed(e:Event) : void
      {
         if(e.target != current) return;
         current.removeEventListener(Event.CLOSE,closed);
         current = null;
         MainScene.activeWindow = null;
         selectActiveWindow(-1);
      }

      public function setRoomsTab(text:String) : void
      {
         roomTitle = text;
         if(tabPage.dataProvider && tabPage.dataProvider[MAP_INDEX])
         {
            tabPage.dataProvider[MAP_INDEX].name = text;
            tabPage.dataProvider.invalidate();
         }
      }

      public function followClanTab(text:String) : void
      {
         if(tabPage.dataProvider && tabPage.dataProvider[BOTS_INDEX]
            && tabPage.dataProvider[BOTS_INDEX].enabled != available(BOTS_INDEX)) updateLocks();
      }

      public function paintRoomsTab(marked:Boolean) : void
      {
         var tab:MovieClip = getRenderer(MAP_INDEX);
         if(tab && tab.textField && tab.textField.textColor != (marked ? RoomsLook.YELLOW : tab.textField.defaultTextFormat.color))
            tab.textField.textColor = marked ? RoomsLook.YELLOW : tab.textField.defaultTextFormat.color;
      }

      public function toggleRoomsTab() : void
      {
         selectActiveWindow(page == MAP_INDEX ? -1 : MAP_INDEX);
      }

      public function selectRoomsTab(on:Boolean) : void
      {
         if(on != (page == MAP_INDEX)) selectActiveWindow(on ? MAP_INDEX : -1);
      }
   }
}
