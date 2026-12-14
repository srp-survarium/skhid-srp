package survarium.friends
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.FocusEvent;
   import flash.events.KeyboardEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ButtonBar;
   import scaleform.clik.controls.ScrollBar;
   import scaleform.clik.controls.ScrollingListSmoothDynam;
   import scaleform.clik.controls.TextInput;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.ListEvent;
   import survarium.chat.GameChat;
   import survarium.data.LocalizationData;
   
   public class FriendsMenu extends UIComponent
   {
      
      protected static var _statusMap:Array = ["friend_state_lobby","friend_state_game","friend_state_offline","friend_state_away","friend_invite"];
      
      protected var _frieds:Array;
      
      protected var _ignored:Array;
      
      protected var _invites:Array;
      
      protected var _onFriends:Boolean = true;
      
      protected var _chat:GameChat;
      
      protected var _res:Array = new Array();
      
      protected var _online:uint = 0;
      
      public var labelTextField:TextField;
      
      public var playersList:ScrollingListSmoothDynam;
      
      public var friendsTab:ButtonBar;
      
      public var btn_friend:Button;
      
      public var btn_close:Button;
      
      public var btn_close2:Button;
      
      public var btn_find:Button;
      
      public var btn_filter:Button;
      
      public var searchComponent:MovieClip;
      
      public var text_inpput:TextInput;
      
      protected var _separatorData:Object = {
         "text":"online",
         "isSeparator":true
      };
      
      public function FriendsMenu()
      {
         super();
         this.btn_friend.addEventListener(ButtonEvent.CLICK,this.findPlayer);
         this.btn_find.addEventListener(ButtonEvent.CLICK,this.findPlayer);
         this.btn_filter.addEventListener(ButtonEvent.CLICK,this.filterFriends);
         this.friendsTab.width = 260;
         this.searchComponent.btn_add.addEventListener(ButtonEvent.CLICK,this.addFriend);
         this.searchComponent.playersList2.addEventListener(ListEvent.INDEX_CHANGE,this.onNewIndex);
         this.searchComponent.playersList2.rowHeight = 25;
         LocalizationData.addButton(this.btn_close2,"close");
         LocalizationData.addButton(this.btn_friend,"add");
         LocalizationData.addButton(this.searchComponent.btn_add,"add");
         LocalizationData.addButton(this.searchComponent.btn_cancel,"cancel");
         LocalizationData.addTextField(this.searchComponent.textFieldLabel,"find_player");
         LocalizationData.addCallback(this.onLocalization,"enter_search_player_name");
         this.playersList.width = 267;
         this.btn_close2.y = int(this.btn_close2.y + 2);
         this.btn_friend.y = this.btn_close2.y;
         this.searchComponent.btn_cancel.addEventListener(ButtonEvent.CLICK,this.closeComponent);
         this.searchComponent.btn_close.addEventListener(ButtonEvent.CLICK,this.closeComponent);
         this.searchComponent.text_inpput.textField.addEventListener(FocusEvent.FOCUS_IN,this.onStartEnter);
         this.searchComponent.text_inpput.textField.addEventListener(FocusEvent.FOCUS_OUT,this.onLostEnter);
         this.searchComponent.text_inpput.textField.addEventListener(KeyboardEvent.KEY_DOWN,this.keyDownHandler);
         this.searchComponent.text_inpput.textField.addEventListener(Event.CHANGE,this.searchInput);
         this.text_inpput.textField.addEventListener(FocusEvent.FOCUS_IN,this.onStartEnterFr);
         this.text_inpput.textField.addEventListener(FocusEvent.FOCUS_OUT,this.onLostEnterFr);
         this.text_inpput.textField.addEventListener(Event.CHANGE,this.searchInputFr);
         var _loc1_:TextInput = this.searchComponent.text_inpput;
         _loc1_.maxChars = 32;
         this.friendsTab.dataProvider = new DataProvider([{
            "name":"Друзья",
            "index":1
         },{
            "name":"Игнор",
            "index":2
         }]);
         this.friendsTab.addEventListener(IndexEvent.INDEX_CHANGE,this.onSelectBtn);
         this.friendsTab.selectedIndex = 0;
      }
      
      public static function getStatus(param1:int) : String
      {
         if(_statusMap[param1])
         {
            return LocalizationData.getName(_statusMap[param1]);
         }
         return "";
      }
      
      override public function set x(param1:Number) : void
      {
         super.x = int(param1 * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      override public function set y(param1:Number) : void
      {
         super.y = int(param1 * MainScene.scaleFactor) / MainScene.scaleFactor;
      }
      
      public function setInvites(param1:Array) : void
      {
         this._invites = param1;
         this.onSelectBtn(null);
      }
      
      public function getPlayersOnline() : uint
      {
         return this._online;
      }
      
      public function setPlayers(param1:Array, param2:Boolean = true) : void
      {
         if(param2)
         {
            this._frieds = new Array();
         }
         else
         {
            this._ignored = new Array();
         }
         this._online = 0;
         var _loc3_:int = 0;
         while(_loc3_ < param1.length)
         {
            param1[_loc3_].status_text = getStatus(param1[_loc3_].status);
            if(param2 && param1[_loc3_].status != 2)
            {
               ++this._online;
            }
            if(param2)
            {
               param1[_loc3_].ignored = false;
               this._frieds.push(param1[_loc3_]);
            }
            else
            {
               param1[_loc3_].ignored = true;
               this._ignored.push(param1[_loc3_]);
            }
            _loc3_++;
         }
         this.onSelectBtn();
      }
      
      public function isIgnored(param1:String) : Boolean
      {
         var _loc2_:int = 0;
         while(_loc2_ < this._ignored.length)
         {
            if(param1 == this._ignored[_loc2_].name)
            {
               return true;
            }
            _loc2_++;
         }
         return false;
      }
      
      public function registerChat(param1:GameChat) : void
      {
         this._chat = param1;
      }
      
      public function fillFoundPlayers(param1:Array) : void
      {
         trace("fillFoundPlayers::",param1.length);
         this.searchComponent.playersList2.dataProvider = new DataProvider(param1);
         this.searchComponent.playersList2.selectedIndex = 0;
         invalidateData();
      }
      
      override protected function configUI() : void
      {
         this.playersList.margin = 0;
         this.playersList.rowStep = 2;
         this.playersList.rowHeight = 27;
         var _loc1_:ScrollBar = new SrvScrollBar();
         _loc1_.height = this.playersList.height;
         _loc1_.y = this.playersList.y;
         _loc1_.x = this.playersList.x + this.playersList.width;
         addChild(_loc1_);
         this.playersList.scrollBar = _loc1_;
         this.playersList.y = 80;
         this.findPlayer();
         this.btn_close.addEventListener(ButtonEvent.CLICK,this.closeMe);
         this.btn_close2.addEventListener(ButtonEvent.CLICK,this.closeMe);
      }
      
      override protected function draw() : void
      {
         if(isInvalid(InvalidationType.DATA))
         {
            this.onNewIndex();
         }
      }
      
      protected function onNewIndex(param1:ListEvent = null) : void
      {
         var _loc3_:Array = null;
         var _loc2_:* = this.searchComponent.playersList2.getRendererAt(this.searchComponent.playersList2.selectedIndex,this.searchComponent.playersList2.scrollPosition);
         if(!_loc2_ || !_loc2_.data)
         {
            return;
         }
         if(this.friendsTab.selectedIndex == 0)
         {
            _loc3_ = this._frieds;
         }
         else
         {
            _loc3_ = this._ignored;
         }
         var _loc4_:int = 0;
         while(_loc4_ < _loc3_.length)
         {
            if(Boolean(_loc2_) && Boolean(_loc2_.data) && _loc2_.data.name == _loc3_[_loc4_].name)
            {
               this.searchComponent.btn_add.enabled = false;
               return;
            }
            _loc4_++;
         }
         this.searchComponent.btn_add.enabled = true;
      }
      
      protected function filterFriends(param1:Event) : void
      {
         trace("FL::filterFriends");
         this.onSelectBtn();
      }
      
      protected function closeMe(param1:Event) : void
      {
         visible = false;
         dispatchEvent(new Event(Event.CLOSE));
      }
      
      protected function closeComponent(param1:Event) : void
      {
         this.searchComponent.visible = false;
         this.searchComponent.btn_add.enabled = false;
         this.searchComponent.playersList2.selectedIndex = -1;
         this.searchComponent.playersList2.dataProvider = new DataProvider(null);
         this.searchComponent.text_inpput.text = "";
         this.onLostEnter(null);
      }
      
      protected function onLocalization(param1:String) : void
      {
         this.friendsTab.dataProvider = new DataProvider([{
            "name":LocalizationData.getName("friends"),
            "index":1
         },{
            "name":LocalizationData.getName("ignored"),
            "index":2
         }]);
         this.btn_filter.data = {"name":LocalizationData.getName("btn_friends_online_filter")};
         this.searchComponent.text_inpput.text = param1;
         this.text_inpput.defaultText = LocalizationData.getName("players_list_filter_text");
      }
      
      protected function addFriend(param1:Event) : void
      {
         var _loc3_:Object = null;
         var _loc2_:* = this.searchComponent.playersList2.getRendererAt(this.searchComponent.playersList2.selectedIndex,this.searchComponent.playersList2.scrollPosition);
         if(Boolean(_loc2_) && Boolean(_loc2_.data))
         {
            _loc3_ = _loc2_.data;
            if(this.friendsTab.selectedIndex == 0)
            {
               ExternalInterface.call("add_friend",_loc3_.id);
            }
            else
            {
               ExternalInterface.call("add_ignore",_loc3_.id);
            }
         }
         this.searchComponent.btn_add.enabled = false;
         this.searchComponent.btn_add.enabled = false;
         this.searchComponent.playersList2.selectedIndex = -1;
         this.searchComponent.playersList2.dataProvider = new DataProvider(null);
         this.searchComponent.text_inpput.text = "";
         this.onLostEnter(null);
      }
      
      protected function onSelectBtn(param1:Event = null) : void
      {
         if(this.friendsTab.selectedIndex == 0)
         {
            this.gotoFriends();
         }
         else
         {
            this.gotoIgnored();
         }
         this.onNewIndex();
      }
      
      protected function keyDownHandler(param1:KeyboardEvent) : void
      {
         if(param1.keyCode == 13)
         {
            this.requestPlayersList(this.searchComponent.text_inpput.textField.text);
         }
      }
      
      protected function filterPlayers(param1:Array, param2:String) : Array
      {
         var _loc4_:uint = 0;
         var _loc5_:String = null;
         var _loc3_:Array = [];
         if(param2 == this.text_inpput.defaultText || param2 == "")
         {
            return param1;
         }
         param2 = param2.toLowerCase();
         if(Boolean(param1) && Boolean(param1.length))
         {
            _loc4_ = 0;
            while(_loc4_ < param1.length)
            {
               _loc5_ = (param1[_loc4_].name as String).toLowerCase();
               if(_loc5_.indexOf(param2) != -1)
               {
                  _loc3_.push(param1[_loc4_]);
               }
               _loc4_++;
            }
         }
         return _loc3_;
      }
      
      protected function searchInputFr(param1:Event = null) : void
      {
         var _loc2_:Array = null;
         trace("Fl::searchInputFr");
         if(this.text_inpput.textField.text.length >= 3)
         {
            _loc2_ = this.friendsTab.selectedIndex == 0 ? this._frieds : this._ignored;
            this._res.length = 0;
            if(this.friendsTab.selectedIndex == 0 && Boolean(this._invites))
            {
               this._res = this._invites.concat();
            }
            this._res = this._res.concat(this.filterPlayers(_loc2_,this.text_inpput.textField.text));
            this.playersList.dataProvider = new DataProvider(this._res);
         }
         else
         {
            this.onSelectBtn();
         }
      }
      
      protected function onLostEnterFr(param1:FocusEvent) : void
      {
         if(this.text_inpput.textField.text == "")
         {
            this.text_inpput.textField.addEventListener(FocusEvent.FOCUS_IN,this.onStartEnterFr);
         }
      }
      
      protected function onStartEnterFr(param1:FocusEvent) : void
      {
         this.text_inpput.textField.removeEventListener(FocusEvent.FOCUS_IN,this.onStartEnterFr);
         this.text_inpput.text = "";
      }
      
      protected function searchInput(param1:Event) : void
      {
         if(this.searchComponent.text_inpput.textField.text.length >= 3)
         {
            this.requestPlayersList(this.searchComponent.text_inpput.textField.text);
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
      
      protected function findButtonClick(param1:ButtonEvent) : void
      {
         this.requestPlayersList(this.searchComponent.text_inpput.textField.text);
      }
      
      protected function requestPlayersList(param1:String) : void
      {
         dispatchEvent(new Event(Event.CONNECT,true));
         ExternalInterface.call("find_players",param1);
      }
      
      protected function findPlayer() : void
      {
         if(this.searchComponent.visible == true)
         {
            this.searchComponent.visible = false;
         }
         else
         {
            this.searchComponent.visible = true;
            stage.focus = this.searchComponent.text_inpput;
            parent.addChild(this);
         }
      }
      
      protected function addSeparators(param1:Array) : void
      {
         var _loc3_:uint = 0;
         var _loc4_:Object = null;
         var _loc2_:int = -1;
         if(param1)
         {
            _loc3_ = 0;
            while(_loc3_ < param1.length)
            {
               if(param1[_loc3_])
               {
                  if(_loc2_ != param1[_loc3_].status)
                  {
                     _loc4_ = {
                        "status_text":param1[_loc3_].status_text,
                        "isSeparator":true,
                        "status":-1
                     };
                     _loc2_ = int(param1[_loc3_].status);
                     param1.splice(_loc3_,0,_loc4_);
                     _loc3_++;
                  }
               }
               _loc3_++;
            }
         }
      }
      
      protected function gotoFriends(param1:ButtonEvent = null) : void
      {
         this._onFriends = true;
         var _loc2_:Array = new Array();
         if(Boolean(this.friendsTab.selectedIndex == 0) && Boolean(this._invites) && Boolean(this._invites.length))
         {
            _loc2_ = this._invites.concat();
         }
         if(this._frieds)
         {
            this._frieds.sortOn(["status","name"]);
         }
         _loc2_ = _loc2_.concat(this.filterPlayers(this._frieds,this.text_inpput.textField.text));
         this.addSeparators(_loc2_);
         this.playersList.dataProvider = new DataProvider(_loc2_);
      }
      
      protected function gotoIgnored(param1:ButtonEvent = null) : void
      {
         this._onFriends = false;
         var _loc2_:Array = new Array();
         _loc2_ = this.filterPlayers(this._ignored,this.text_inpput.textField.text);
         this.playersList.dataProvider = new DataProvider(_loc2_);
      }
   }
}

