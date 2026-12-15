package survarium.controls
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import scaleform.clik.constants.ConstrainMode;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.utils.Constraints;
   import survarium.buttons.ButtonFriends;
   import survarium.data.LocalizationData;
   
   public class BottomPanel extends UIComponent
   {
      
      public var tabsBar:ButtonBarBottom;
      
      public var btn_friends:ButtonFriends;
      
      public var btn1:Button;
      
      public var btn2:Button;
      
      public var btn3:Button;
      
      public var background:Sprite;
      
      public var buttons_block:MovieClip;
      
      public var barInvites:ButtonBarBottom;
      
      public var debugLine:Sprite;
      
      protected var _tabs:Array = [];
      
      protected var _invites:Array = [];
      
      public function BottomPanel()
      {
         super();
         this.buttons_block.mouseEnabled = false;
         this.buttons_block.mouseChildren = false;
         this.debugLine.visible = false;
      }
      
      public function addIvite(param1:Object) : void
      {
         this._invites.push({
            "id":param1.id,
            "type":param1.type,
            "name":param1.name,
            "text":param1.text
         });
         this.barInvites.dataProvider = new DataProvider(this._invites);
         this.barInvites.validateNow();
         this.updateInvitesPos();
      }
      
      public function removeInvite(param1:uint) : void
      {
         var _loc2_:int = 0;
         while(_loc2_ < this._invites.length)
         {
            if(this._invites[_loc2_].id == param1)
            {
               this._invites.splice(_loc2_,1);
               break;
            }
            _loc2_++;
         }
         this.barInvites.dataProvider = new DataProvider(this._invites);
         this.barInvites.validateNow();
         this.updateInvitesPos();
      }
      
      public function hasTab(param1:uint) : Boolean
      {
         if(!this._tabs)
         {
            return false;
         }
         var _loc2_:int = 0;
         while(_loc2_ < this._tabs.length)
         {
            if(this._tabs[_loc2_].id == param1)
            {
               return true;
            }
            _loc2_++;
         }
         return false;
      }
      
      public function addTab(param1:Object) : void
      {
         var _loc3_:int = 0;
         var _loc4_:uint = 0;
         var _loc2_:int = -1;
         if(this.hasTab(param1.id))
         {
            return;
         }
         if(this.tabsBar.selectedIndex != -1)
         {
            _loc2_ = int(this._tabs[this.tabsBar.selectedIndex].id);
         }
         this._tabs.push({
            "id":param1.id,
            "channels":param1.channels,
            "name":param1.name,
            "icon":param1.channel_to_send,
            "closable":param1.closable,
            "channel_to_send":param1.channel_to_send,
            "index":param1.id + 1,
            "bool_save_history":param1.save_history,
            "tabs_group_id":param1.tabs_group_id
         });
         this._tabs.sortOn("id");
         this.tabsBar.dataProvider = new DataProvider(this._tabs);
         this.tabsBar.dataProvider.invalidate();
         if(_loc2_ != -1)
         {
            _loc3_ = int(this._tabs.length);
            _loc4_ = 0;
            while(_loc4_ < _loc3_)
            {
               if(this._tabs[_loc4_].id == _loc2_)
               {
                  this.tabsBar.selectedIndex = _loc4_;
                  break;
               }
               _loc4_++;
            }
         }
      }
      
      public function removeTab(param1:uint) : void
      {
         var _loc2_:int = 0;
         while(_loc2_ < this._tabs.length)
         {
            if(this._tabs[_loc2_].id == param1)
            {
               this._tabs.splice(_loc2_,1);
               break;
            }
            _loc2_++;
         }
         this.tabsBar.dataProvider = new DataProvider(this._tabs);
      }
      
      override protected function preInitialize() : void
      {
         constraints = new Constraints(this,ConstrainMode.REFLOW);
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         this.tabsBar.setMaxFit(true);
         this.barInvites.setMaxFit(true);
         this.tabsBar.y = 3;
         constraints.addElement("btn_friends",this.btn_friends,Constraints.LEFT);
         constraints.addElement("buttons_block",this.buttons_block,Constraints.RIGHT);
         LocalizationData.addTextField(this.buttons_block.textField,"settings");
         this.btn_friends.toggle = true;
         stage.addEventListener(Event.RESIZE,this.onStageResize,false,-1);
         this.btn_friends.addEventListener(Event.RESIZE,this.onStageResize,false,-1);
         this.tabsBar.addEventListener(Event.RESIZE,this.resizeTab);
         this.barInvites.width = 400;
         addChild(this.tabsBar);
         this.barInvites.addEventListener(ButtonEvent.CLICK,this.onInviteItemClick);
      }
      
      protected function onInviteItemClick(param1:Event) : void
      {
         var _loc2_:Boolean = !PlayerInfo.isInSquad;
         if(!param1.target || !param1.target.data)
         {
            return;
         }
         param1.target.data.acceptable = _loc2_;
         Message.showMessage(45,"invite",param1.target.data,true);
      }
      
      protected function updateInvitesPos() : void
      {
         this.barInvites.x = this.background.width - int(this.barInvites.container.width / this.barInvites.container.scaleX);
         this.resizeTab();
      }
      
      protected function resizeTab(param1:Event = null) : void
      {
         this.background.x = 0;
         this.background.width = this.buttons_block.x + this.buttons_block.width;
         this.debugLine.x = this.background.width * 0.75;
         this.barInvites.setMaxSize(this.background.width / 3.2);
         this.tabsBar.setMaxSize(this.barInvites.x - this.tabsBar.x);
         this.tabsBar.invalidate(InvalidationType.RENDERERS);
      }
      
      protected function onStageResize(param1:Event = null) : void
      {
         this.y = MainScene.stageHeight - height + 6;
         var _loc2_:Number = MainScene.scaleFactor;
         setActualSize(stage.stageWidth / _loc2_,height);
         setSize(stage.stageWidth / _loc2_,height);
         constraints.update(stage.stageWidth / _loc2_,_height);
         invalidate(InvalidationType.SETTINGS);
         this.tabsBar.x = this.btn_friends.x + this.btn_friends.width;
         this.resizeTab();
      }
   }
}

