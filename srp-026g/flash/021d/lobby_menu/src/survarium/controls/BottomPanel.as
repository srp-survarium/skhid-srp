package survarium.controls
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.controls.Button;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import survarium.buttons.ButtonFriends;
   import survarium.constants.ChatTab;
   import survarium.rooms.RoomsWindow;

   public class BottomPanel extends UIComponent
   {
      public var tabsBar:ButtonBarBottom;
      public var btn_friends:ButtonFriends;
      public var background:Sprite;
      public var buttons_block:MovieClip;
      public var barInvites:ButtonBarBottom;
      public var debugLine:Sprite;
      private var _tabs:Array = [];
      private var _invites:Array = [];

      public function BottomPanel()
      {
         super();
         debugLine.visible = false;
         mouseEnabled = false;
         buttons_block.mouseEnabled = false;
         buttons_block.mouseChildren = true;
         btnShowLogList.visible = true;
         btnShowLogList.enabled = true;
         background.mouseEnabled = background.mouseChildren = false;
      }

      public function get btnFriends() : ButtonFriends { return btn_friends; }
      public function get btnShowLogList() : Button { return buttons_block.btn3; }

      // Never send the retired matches list's responses to the Players page.
      public static function matchesTake(rows:Array) : Boolean
      {
         if(!rows || !rows.length || !rows[0]) return false;
         var first:Object = rows[0];
         return Number(first.place) >= 2000000000 || /^(M1|M2|J1);/.test(first.nickname);
      }

      public function addIvite(data:Object) : void
      {
         this._invites.push({
            "id":data.id,
            "type":data.type,
            "name":data.name,
            "text":data.text
         });
         this.barInvites.dataProvider = new DataProvider(this._invites);
         this.barInvites.validateNow();
         this.updateInvitesPos();
      }

      public function removeInvite(id:uint) : void
      {
         var j:int = 0;
         while(j < this._invites.length)
         {
            if(this._invites[j].id == id)
            {
               this._invites.splice(j,1);
               break;
            }
            j++;
         }
         this.barInvites.dataProvider = new DataProvider(this._invites);
         this.barInvites.validateNow();
         this.updateInvitesPos();
      }

      public function hasTab(id:uint) : Boolean
      {
         if(!this._tabs)
         {
            return false;
         }
         var j:int = 0;
         while(j < this._tabs.length)
         {
            if(this._tabs[j].id == id)
            {
               return true;
            }
            j++;
         }
         return false;
      }

      public function addTab(data:Object) : void
      {
         var l:int = 0;
         var i:uint = 0;
         var oldSelected:int = -1;
         if(this.hasTab(data.id))
         {
            return;
         }
         if(this.tabsBar.selectedIndex != -1)
         {
            oldSelected = int(this._tabs[this.tabsBar.selectedIndex].id);
         }
         this._tabs.push({
            "id":data.id,
            "channels":data.channels,
            "name":data.name,
            "icon":data.channel_to_send,
            "closable":data.closable,
            "channel_to_send":data.channel_to_send,
            "index":data.id + 1,
            "bool_save_history":data.save_history,
            "tabs_group_id":data.tabs_group_id
         });
         this._tabs.sortOn("id",Array.NUMERIC);
         this.roomChatAfterGeneral();
         this.tabsBar.dataProvider = new DataProvider(this._tabs);
         this.tabsBar.dataProvider.invalidate();
         if(oldSelected != -1)
         {
            l = int(this._tabs.length);
            i = 0;
            while(i < l)
            {
               if(this._tabs[i].id == oldSelected)
               {
                  this.tabsBar.selectedIndex = i;
                  break;
               }
               i++;
            }
         }
      }

      public function removeTab(id:uint) : void
      {
         var j:int = 0;
         while(j < this._tabs.length)
         {
            if(this._tabs[j].id == id)
            {
               this._tabs.splice(j,1);
               break;
            }
            j++;
         }
         this.tabsBar.dataProvider = new DataProvider(this._tabs);
      }

      override protected function configUI() : void
      {
         super.configUI();
         tabsBar.setMaxFit(true);
         barInvites.setMaxFit(true);
         tabsBar.y = 3;
         btnFriends.toggle = true;
         stage.addEventListener(Event.RESIZE,onStageResize,false,-1);
         btnFriends.addEventListener(Event.RESIZE,onStageResize);
         barInvites.addEventListener(Event.RESIZE,updateInvitesPos);
         barInvites.width = 400;
         addChild(tabsBar);
         barInvites.addEventListener(ButtonEvent.CLICK,onInviteItemClick);
         onStageResize();
         if(!RoomsWindow.me) RoomsWindow.me = new RoomsWindow(this);
      }

      private function onInviteItemClick(e:Event) : void
      {
         if(!e.target || !e.target.data) return;
         e.target.data.acceptable = !PlayerInfo.isInSquad;
         Message.showMessage("invite",e.target.data,true);
      }

      private function onStageResize(e:Event = null) : void
      {
         x = (MainScene.stageWidth - 1920) / 2;
         y = MainScene.stageHeight - 32;
         background.width = 1920;
         tabsBar.x = btnFriends.x + btnFriends.width;
         barInvites.setMaxSize(1920 / 3.2);
         updateInvitesPos();
      }

      private function updateInvitesPos(e:Event = null) : void
      {
         barInvites.x = 1864 - (_invites.length ? barInvites.container.width : 0);
         tabsBar.setMaxSize(barInvites.x - tabsBar.x);
         tabsBar.invalidateData();
         if(RoomsWindow.me) RoomsWindow.me.layout();
      }

      // The tabs sorted by id: a room's chat goes right after the general
      // chat's (the owner's of 2026-10-20: "[General Chat] [Room Chat]").
      private function roomChatAfterGeneral() : void
      {
         var room:int = -1;
         var general:int = -1;
         for(var i:int = 0; i < this._tabs.length; i++)
         {
            if(this._tabs[i].id == ChatTab.ROOM)
            {
               room = i;
            }
            else if(this._tabs[i].id == ChatTab.GENERAL)
            {
               general = i;
            }
         }
         if(room < 0 || general < 0 || room == general + 1)
         {
            return;
         }
         var tab:Object = this._tabs.splice(room,1)[0];
         if(room < general)
         {
            general--;
         }
         this._tabs.splice(general + 1,0,tab);
      }
   }
}
