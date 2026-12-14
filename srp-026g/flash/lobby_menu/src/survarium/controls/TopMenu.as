package survarium.controls
{
   import flash.display.MovieClip;
import flash.events.Event;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import survarium.data.LocalizationData;
   import survarium.rooms.RoomsLook;
   import survarium.rooms.RoomsWindow;
   
   public class TopMenu extends UIComponent
   {
      
      public var tabPage:ButtonBar;
      
      public const CHAR_INDEX:uint = 0;
      
      public const SHOP_INDEX:uint = 2;
      
      public const INV_INDEX:uint = 1;
      
      public const CLAN_INDEX:uint = 3;
      
      public const QUESTS_INDEX:uint = 6;
      
      public const RANK_INDEX:uint = 5;
      
      public const MAP_INDEX:uint = 4;
      
      protected var sceneContainer:MovieClip;
      
      protected var currentUI:UIWindow;
      
      protected var locked:Boolean = false;
      
      protected var _byUser:Boolean = true;
      
// The map's tab is the rooms' (survarium.rooms): on as the Clan tab
      // is, chosen while the rooms window is open (not then a choice of the
      // player's), its label yellow in a room.
      private var _roomsTabOn:Boolean = true;

      private var _roomsSyncing:Boolean;

private var _roomsLabel:TextField;

      private var _roomsLabelColour:uint;
      
      public function TopMenu()
      {
         super();
         LocalizationData.addCallback(this.fill_windows,"character");
      }
      
      public function get inventoryTab() : MovieClip
      {
         return this.getRenderer(this.INV_INDEX);
      }
      
      public function get questsTab() : MovieClip
      {
         return this.getRenderer(this.QUESTS_INDEX);
      }
      
      public function get skillsTab() : MovieClip
      {
         return this.getRenderer(this.CHAR_INDEX);
      }
      
      // The missions: the seventh tab, past the bar's width (as today's quest button had them), open
      // from the faction's icon and name in the top bar (StatusPanel) until the shop goes into the
      // inventory's window and they take its place among the tabs (ui-021-look.md).
      public function toggleQuests() : void
      {
         var tab:Object = this.tabPage.dataProvider[this.QUESTS_INDEX];
         if(tab != null && tab.enabled === false)
         {
            return;
         }
         this.selectActiveWindow(this.getActiveWindow() == this.QUESTS_INDEX ? -1 : int(this.QUESTS_INDEX));
      }

      private function setByUser(value:Boolean) : void
      {
         trace("setByUser",value);
         _byUser = value;
         stackTrace("_affectByUser");
      }
      
      public function selectActiveWindow(windowIndex:int, byUser:Boolean = true) : void
      {
         trace("selectActiveWindow::",windowIndex,byUser);
         if(windowIndex != -1 && this.tabPage.selectedIndex != windowIndex)
         {
            this.setByUser(byUser);
         }
         this.tabPage.selectedIndex = windowIndex;
      }
      
      public function getActiveWindow() : int
      {
         return this.tabPage.selectedIndex;
      }
      
      public function inventoryLocked() : Boolean
      {
         return this.locked;
      }
      
      public function setActiveFaction(faction:int) : void
      {
      }
      
      public function getRenderer(tabIndex:int) : MovieClip
      {
         return this.tabPage.getButtonAt(tabIndex);
      }
      
      public function lockIndex(tabIndex:int, isLocked:Boolean) : void
      {
         var tabData:Object = this.tabPage.dataProvider[tabIndex];
         if(tabData)
         {
            tabData.enabled = !isLocked;
         }
trace("lockIndex",tabIndex);
         this.tabPage.dataProvider.invalidate();
      }
      
      public function lockInventory(isLocked:Boolean) : void
      {
         if(this.locked == isLocked)
         {
            return;
         }
         locked = isLocked;
         this.tabPage.dataProvider[this.CHAR_INDEX] = {
            name:LocalizationData.getName("character"),
            icon:1,
            enabled:!isLocked
         };
         this.tabPage.dataProvider[this.SHOP_INDEX] = {
            name:LocalizationData.getName("shop"),
            icon:SHOP_ICON,
            enabled:!isLocked
         };
         this.tabPage.dataProvider[this.INV_INDEX] = {
            name:LocalizationData.getName("inventrory"),
            icon:2,
            enabled:!isLocked
         };
         if((this.tabPage.selectedIndex == this.SHOP_INDEX || this.tabPage.selectedIndex == this.INV_INDEX || this.tabPage.selectedIndex == this.CHAR_INDEX) && isLocked == true)
         {
            this.tabPage.selectedIndex = -1;
         }
         this.tabPage.dataProvider.invalidate();
      }
      
      // The tabs' icons: 0.21's medallions (LobbyMenu_TopPanelIcons, TabToggleButton), a row each:
      // the character's hood, the backpack, the target of the missions, the handshake of the clan,
      // the map's compass (the rooms, in the map's place), the ranking's star. 0.21 had no shop tab
      // (its shop is a page of the inventory's window, the owner's pick for a later step of
      // ui-021-look.md): the backpack until then.
      private static const SHOP_ICON:int = 2;

      private static const MAP_ICON:int = 5;

      protected function fill_windows(section:String) : void
      {
         this.tabPage.dataProvider = new DataProvider([{
            name:LocalizationData.getName("character"),
            icon:1
         },{
            name:LocalizationData.getName("inventrory"),
            icon:2
         },{
            name:LocalizationData.getName("shop"),
            icon:SHOP_ICON
         },{
            name:LocalizationData.getName("clan"),
            icon:4
         },{
            name:LocalizationData.getName("map"),
            icon:MAP_ICON,
            enabled:false
         },{
            name:LocalizationData.getName("st_srp_players_title"),
            icon:6
         },{
            name:LocalizationData.getName("missions"),
            icon:3,
            enabled:true
         }]);
         this.tabPage.addEventListener(IndexEvent.INDEX_CHANGE,this.changeActiveMenu);
         this.nameRoomsTab();
      }
      
      protected function changeActiveMenu(event:IndexEvent) : void
      {
         if(MainScene.activePop && MainScene.activePop.closePopup)
         {
            MainScene.activePop.closePopup();
         }
         if(this.currentUI && this.currentUI.visible == true)
         {
            this.currentUI.removeEventListener(Event.CLOSE,this.onClose);
            this.currentUI.closeWindow();
            MainScene.activeWindow = null;
         }
if(this.tabPage.selectedIndex == this.CHAR_INDEX)
         {
            currentUI = this.sceneContainer["charWindow"];
         }
         else if(this.tabPage.selectedIndex == this.INV_INDEX)
         {
            currentUI = this.sceneContainer["inventory_list"];
            this.sceneContainer["inventory_list"].toggleShopMode(false);
         }
         else if(this.tabPage.selectedIndex == this.SHOP_INDEX)
         {
            currentUI = this.sceneContainer["inventory_list"];
            this.sceneContainer["inventory_list"].toggleShopMode(true);
         }
         else if(this.tabPage.selectedIndex == this.QUESTS_INDEX)
         {
            currentUI = this.sceneContainer["questWindow"];
            trace("QUESTS_INDEX",this.currentUI);
            this.sceneContainer["questWindow"].onActivate();
         }
         else if(this.tabPage.selectedIndex == this.RANK_INDEX)
         {
            currentUI = this.sceneContainer["ranking"];
            this.sceneContainer["ranking"].onActivate();
         }
         else if(this.tabPage.selectedIndex == this.CLAN_INDEX)
         {
            currentUI = this.sceneContainer["clanWindow"];
            this.sceneContainer["clanWindow"].onActivate();
         }
         else
         {
            currentUI = null;
            MainScene.activeWindow = null;
         }
         if(this.currentUI)
         {
            trace("changeActiveMenu",this._byUser);
            MainScene.activeWindow = this.currentUI;
            if(this.sceneContainer["victory_screen"] && this.sceneContainer["victory_screen"].parent)
            {
               this.sceneContainer.addChildAt(this.currentUI,Math.max(this.sceneContainer.getChildIndex(this.sceneContainer["victory_screen"]) - 1,0));
            }
            else
            {
               this.sceneContainer.addChild(this.currentUI);
            }
            this.currentUI.activate(true,this._byUser);
            this.currentUI.addEventListener(Event.CLOSE,this.onClose);
         }
         else
         {
            MainScene.activeWindow = null;
         }
         _byUser = true;
         this.roomsTabChanged();
      }
      
      protected function onClose(event:Event) : void
      {
         this.currentUI.removeEventListener(Event.CLOSE,this.onClose);
         this.tabPage.selectedIndex = -1;
      }
      
      override protected function configUI() : void
      {
         sceneContainer = parent.parent as MovieClip;
         this.sceneContainer["shop_list"].visible = false;
         this.sceneContainer["charWindow"].visible = false;
         this.sceneContainer["inventory_list"].visible = false;
         this.sceneContainer["ranking"].visible = false;
      }
      
      // The rooms' tab: its label (the rooms window's), on as the Clan tab
      // is: the lobby locks its tabs for a moment while it loads, and ours
      // then waits with them.
      public function setRoomsTab(text:String) : void
      {
         try
         {
            var clan:Object = this.tabPage.dataProvider[this.CLAN_INDEX];
            this._roomsTabOn = clan == null || clan.enabled !== false;
            this.tabPage.dataProvider[this.MAP_INDEX] = {
               "name":text,
               "icon":MAP_ICON,
               "enabled":this._roomsTabOn
            };
            this.tabPage.dataProvider.invalidate();
         }
         catch(e:Error)
         {
         }
      }

      // Each frame: the Clan tab's lock came or went, ours follows.
      public function followClanTab(text:String) : void
      {
         try
         {
            var clan:Object = this.tabPage.dataProvider[this.CLAN_INDEX];
            if((clan == null || clan.enabled !== false) != this._roomsTabOn)
            {
               this.setRoomsTab(text);
            }
         }
         catch(e:Error)
         {
         }
      }

      // Each frame: the rooms' tab (0.21's map medallion) with its label yellow while `marked` (in a
      // room or a room's queue; the owner's of 2026-10-20).
      public function paintRoomsTab(marked:Boolean) : void
      {
         try
         {
            var tab:* = this.getRenderer(this.MAP_INDEX);
            if(tab != null)
            {
               this.colourRoomsLabel(tab.textField as TextField,marked);
            }
         }
         catch(e:Error)
         {
         }
      }

      // The tab's label: yellow while marked, its own colour otherwise (the
      // tab sets it again on each state: ours each frame).
      private function colourRoomsLabel(field:TextField, marked:Boolean) : void
      {
         if(field == null)
         {
            return;
         }
         if(field != this._roomsLabel)
         {
            this._roomsLabel = field;
            this._roomsLabelColour = field.textColor;
         }
         if(marked)
         {
            if(field.textColor != RoomsLook.YELLOW)
            {
               field.textColor = RoomsLook.YELLOW;
            }
         }
         else if(field.textColor == RoomsLook.YELLOW)
         {
            field.textColor = this._roomsLabelColour;
         }
      }

      // R (LobbyMenu.lobbyKey): the rooms' tab chosen, as a click on it, or left when it is chosen.
      public function toggleRoomsTab() : void
      {
         if(!this._roomsTabOn)
         {
            return;
         }
         this.selectActiveWindow(this.tabPage.selectedIndex == this.MAP_INDEX ? -1 : int(this.MAP_INDEX));
      }
      
      // The rooms window opened or closed: our tab follows, chosen while it
      // is open, without that choice opening or closing it again.
      public function selectRoomsTab(on:Boolean) : void
      {
         this._roomsSyncing = true;
         try
         {
            var at:int = this.tabPage.selectedIndex;
            if(on && at != this.MAP_INDEX)
            {
               this.selectActiveWindow(this.MAP_INDEX);
            }
            else if(!on && at == this.MAP_INDEX)
            {
               this.selectActiveWindow(-1);
            }
         }
         catch(e:Error)
         {
         }
         this._roomsSyncing = false;
      }
      
      // The tabs made: the map's (its index, which the game leaves off) is
      // the rooms': Rooms, and the countdown while their window is hidden.
      private function nameRoomsTab() : void
      {
         try
         {
            RoomsWindow.topMenu = this;
            if(RoomsWindow.me != null)
            {
               RoomsWindow.me.retitle();
            }
            else
            {
               this.setRoomsTab(LocalizationData.getName("st_srp_rooms_servers"));
            }
         }
         catch(err:Error)
         {
         }
      }

      // A tab chosen: the rooms' opens their window; another closes it (as
      // the game's own windows do).
      private function roomsTabChanged() : void
      {
         try
         {
            RoomsWindow.topMenu = this;
            if(RoomsWindow.me != null && !this._roomsSyncing)
            {
               RoomsWindow.me.tabChosen(this.tabPage.selectedIndex == this.MAP_INDEX);
            }
         }
         catch(err:Error)
         {
         }
      }
   }
}

