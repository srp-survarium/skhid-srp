package survarium.friends
{
   import com.greensock.TweenLite;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.FocusEvent;
   import flash.events.KeyboardEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ScrollingList;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ListEvent;
   import survarium.controls.PlayerInfo;
   import survarium.data.LocalizationData;
   
   public class SquadList extends UIComponent
   {
      
      public var list:ScrollingList;
      
      public var textFieldLabel:TextField;
      
      public var searchComponent:MovieClip;
      
      public var background:MovieClip;
      
      public var border_left:Button;
      
      public var arrow:MovieClip;
      
      private var _squadList:Array = [];
      
      public var playBtn:Button;
      
      protected var _squadTypes:Array = [];
      
      public function SquadList()
      {
         super();
      }
      
      public function fillFoundPlayers(param1:Array) : void
      {
         trace("fillFoundPlayers::",param1.length);
         this.searchComponent.playersList2.dataProvider = new DataProvider(param1);
         this.searchComponent.playersList2.selectedIndex = 0;
         invalidateData();
      }
      
      protected function onLocalization(param1:String) : void
      {
         this.searchComponent.text_inpput.text = param1;
      }
      
      protected function closeComponent(param1:Event = null) : void
      {
         this.searchComponent.visible = false;
         this.searchComponent.playersList2.selectedIndex = -1;
         this.searchComponent.playersList2.dataProvider = new DataProvider(null);
         this.searchComponent.text_inpput.text = "";
         this.onLostEnter(null);
      }
      
      protected function searchInput(param1:Event) : void
      {
         if(this.searchComponent.text_inpput.textField.text.length >= 3)
         {
            this.requestPlayersList(this.searchComponent.text_inpput.textField.text);
         }
      }
      
      protected function requestPlayersList(param1:String) : void
      {
         dispatchEvent(new Event(Event.CONNECT,true));
         ExternalInterface.call("find_players",param1);
      }
      
      protected function keyDownHandler(param1:KeyboardEvent) : void
      {
         if(param1.keyCode == 13)
         {
            this.addFriend();
         }
      }
      
      protected function addFriend(param1:Event = null) : void
      {
         var _loc3_:Object = null;
         var _loc2_:* = this.searchComponent.playersList2.getRendererAt(this.searchComponent.playersList2.selectedIndex,this.searchComponent.playersList2.scrollPosition);
         if(Boolean(_loc2_) && Boolean(_loc2_.data))
         {
            _loc3_ = _loc2_.data;
            trace("invite_to_squad::",_loc3_.name);
            ExternalInterface.call("invite_to_squad",_loc3_.name);
         }
         trace("disable22");
         this.searchComponent.btn_add.enabled = false;
         this.searchComponent.playersList2.selectedIndex = -1;
         this.searchComponent.playersList2.dataProvider = new DataProvider(null);
         this.searchComponent.text_inpput.text = "";
         this.onLostEnter(null);
      }
      
      protected function onNewIndex(param1:ListEvent = null) : void
      {
         var _loc3_:Array = null;
         var _loc2_:* = this.searchComponent.playersList2.getRendererAt(this.searchComponent.playersList2.selectedIndex,this.searchComponent.playersList2.scrollPosition);
         trace("onNewIndex::",_loc2_);
         if(!_loc2_ || !_loc2_.data)
         {
            this.searchComponent.btn_add.enabled = false;
            return;
         }
         this.searchComponent.btn_add.enabled = Boolean(PlayerInfo.commander && !PlayerInfo.isSquadFull);
         _loc3_ = this._squadList;
         var _loc4_:int = 0;
         while(_loc4_ < _loc3_.length)
         {
            if(Boolean(_loc2_) && Boolean(_loc2_.data) && Boolean(_loc3_[_loc4_]) && _loc2_.data.name == _loc3_[_loc4_].name)
            {
               trace("disable11");
               this.searchComponent.btn_add.enabled = false;
               return;
            }
            _loc4_++;
         }
      }
      
      protected function onLostEnter(param1:FocusEvent) : void
      {
         if(this.searchComponent.text_inpput.textField.text == "")
         {
            this.searchComponent.text_inpput.textField.addEventListener(FocusEvent.FOCUS_IN,this.onStartEnter);
            this.searchComponent.text_inpput.text = LocalizationData.getName("enter_search_player_name");
         }
      }
      
      protected function onStartEnter(param1:FocusEvent) : void
      {
         this.searchComponent.text_inpput.textField.removeEventListener(FocusEvent.FOCUS_IN,this.onStartEnter);
         this.searchComponent.text_inpput.text = "";
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         LocalizationData.addButton(this.searchComponent.btn_add,"add");
         LocalizationData.addButton(this.searchComponent.btn_cancel,"cancel");
         LocalizationData.addTextField(this.searchComponent.textFieldLabel,"find_player");
         this.arrow.mouseEnabled = false;
         this.searchComponent.btn_close.addEventListener(ButtonEvent.CLICK,this.closeComponent);
         this.searchComponent.btn_cancel.addEventListener(ButtonEvent.CLICK,this.closeComponent);
         this.searchComponent.text_inpput.textField.addEventListener(FocusEvent.FOCUS_IN,this.onStartEnter);
         this.searchComponent.text_inpput.textField.addEventListener(FocusEvent.FOCUS_OUT,this.onLostEnter);
         this.searchComponent.text_inpput.textField.addEventListener(KeyboardEvent.KEY_DOWN,this.keyDownHandler);
         this.searchComponent.text_inpput.textField.addEventListener(Event.CHANGE,this.searchInput);
         this.searchComponent.btn_add.addEventListener(ButtonEvent.CLICK,this.addFriend);
         this.searchComponent.btn_add.enabled = false;
         this.searchComponent.playersList2.addEventListener(ListEvent.INDEX_CHANGE,this.onNewIndex);
         this._squadList.length = 1;
         this.list.dataProvider = new DataProvider(this._squadList);
         this.textFieldLabel.defaultTextFormat = this.textFieldLabel.getTextFormat();
         LocalizationData.addTextField(this.textFieldLabel,"squad");
         this.list.addEventListener(ListEvent.ITEM_CLICK,this.onItemClick);
         this.searchComponent.visible = false;
         LocalizationData.addCallback(this.onLocalization,"enter_search_player_name");
         this.updateSize();
         this.border_left.addEventListener(ButtonEvent.CLICK,this.onRenderReaction);
      }
      
      protected function onRenderReaction(param1:Event) : void
      {
         this.arrow.scaleX *= -1;
         layoutData.offsetH += 82 * this.arrow.scaleX;
         this.closeComponent();
         TweenLite.to(this,0.2,{"x":x + 82 * this.arrow.scaleX});
      }
      
      private function updateSize() : void
      {
         var _loc5_:Object = null;
         trace("updateSize",this.list.dataProvider.length,this.list.rowHeight);
         var _loc1_:Boolean = this.list.dataProvider[this.list.dataProvider.length - 1] != null;
         this.list.height = this.list.dataProvider.length * this.list.rowHeight;
         this.background.height = this.list.dataProvider.length * this.list.rowHeight + (_loc1_ ? 63 : 41);
         this.border_left.height = this.background.height - 8;
         this.arrow.y = (this.border_left.height - this.arrow.height) / 2;
         var _loc2_:uint = 1;
         var _loc3_:uint = 0;
         var _loc4_:int = 0;
         while(_loc4_ < this._squadList.length)
         {
            _loc5_ = this._squadList[_loc4_];
            if(_loc5_)
            {
               _loc3_++;
            }
            if(Boolean(_loc5_) && !_loc5_.ready)
            {
               _loc2_ = 0;
            }
            _loc4_++;
         }
         PlayerInfo.isInSquad = _loc3_ > 0;
         PlayerInfo.isSquadFull = _loc3_ == 3;
         this.onNewIndex();
         trace("SL::updateSize::",_loc3_,PlayerInfo.commander,_loc2_,this.playBtn);
      }
      
      private function onItemClick(param1:ListEvent) : void
      {
         trace("onItemClick::",param1);
         if(this.searchComponent.visible == true)
         {
            this.closeComponent();
         }
         else if((!param1.itemData || param1.itemData.index != 0) && PlayerInfo.commander)
         {
            this.searchComponent.visible = true;
            stage.focus = this.searchComponent.text_inpput;
         }
      }
      
      public function isInSquad(param1:String) : Boolean
      {
         var _loc3_:Object = null;
         var _loc2_:int = 0;
         while(_loc2_ < this._squadList.length)
         {
            _loc3_ = this._squadList[_loc2_];
            if(Boolean(_loc3_) && _loc3_.name == param1)
            {
               return true;
            }
            _loc2_++;
         }
         return true;
      }
      
      public function set_squad_player_type(param1:uint, param2:uint) : void
      {
         trace("set_squad_player_type",param1,param2,this._squadList[param1]);
         var _loc3_:Object = this._squadList[param1];
         if(_loc3_)
         {
            _loc3_.type = param2;
         }
         this._squadTypes[param1] = param2;
         this.list.dataProvider = new DataProvider(this._squadList);
         this.updateSize();
      }
      
      public function set_squad_player(param1:uint, param2:uint, param3:String, param4:Boolean, param5:uint) : void
      {
         var _loc6_:int = int(this._squadTypes[param1]);
         trace("set_squad_player",param1,this._squadList.length,_loc6_);
         this._squadList[param1] = {
            "index":param1,
            "id":param2,
            "name":param3,
            "ready":param4,
            "type":_loc6_
         };
         this._squadList.length = 3;
         this.list.dataProvider = new DataProvider(this._squadList);
         this.updateSize();
      }
      
      public function remove_squad_player(param1:uint) : void
      {
         trace("remove_squad_player",param1,this._squadList.length);
         if(this._squadList[param1])
         {
            this._squadList[param1] = null;
         }
         if(param1 == 0)
         {
            this._squadList.length = 1;
         }
         this.list.dataProvider = new DataProvider(this._squadList);
         this.updateSize();
      }
   }
}

