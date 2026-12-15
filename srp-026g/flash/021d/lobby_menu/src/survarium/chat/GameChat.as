package survarium.chat
{
   import flash.events.Event;
   import flash.events.FocusEvent;
   import flash.events.KeyboardEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.events.ComponentEvent;
   import survarium.data.LocalizationData;
   
   public class GameChat extends Chat
   {
      
      protected static const NICKNAME_ENEMY:String = "WhiteNameEnemy";
      
      public var messageContainer:MessageLogList;
      
      public var textFieldName:TextField;
      
      public function GameChat()
      {
         super();
      }
      
      override public function set width(param1:Number) : void
      {
         text_inpput.setSize(param1 - 140 - text_inpput.x,text_inpput.height);
         super.width = param1;
      }
      
      override public function set height(param1:Number) : void
      {
         text_inpput.y = param1 - 476;
         super.height = param1;
      }
      
      override public function focusTab(param1:uint) : void
      {
         super.focusTab(param1);
         this.updateChatData();
      }
      
      override public function set_focus_handler(param1:Boolean) : void
      {
         if(param1)
         {
            text_inpput.textField.addEventListener(FocusEvent.FOCUS_IN,this.start_enter_text);
         }
         else
         {
            text_inpput.textField.removeEventListener(FocusEvent.FOCUS_IN,this.start_enter_text);
         }
      }
      
      public function startEnterMessage() : void
      {
         if(Boolean(_data.tabs[_activeMode]) && Boolean(_data.tabs[_activeMode][_activeTab]))
         {
            this.textFieldName.text = _data.tabs[_activeMode][_activeTab].name + ":";
         }
         this.textFieldName.visible = true;
         text_inpput.x = this.textFieldName.width - 2;
         text_inpput.visible = true;
         stage.focus = text_inpput.textField;
      }
      
      public function stopEnterMessage() : void
      {
         this.textFieldName.visible = true;
         this.textFieldName.visible = false;
         stage.focus = null;
         text_inpput.visible = false;
      }
      
      public function nextTab() : void
      {
         ++_activeTab;
         if(_activeTab == _data.tabs[_activeMode].length)
         {
            _activeTab = 0;
         }
         if(this.textFieldName)
         {
            this.textFieldName.text = _data.tabs[_activeMode][_activeTab].name + ":";
            text_inpput.x = this.textFieldName.width - 2;
         }
      }
      
      public function clear() : void
      {
         this.messageContainer.clear(true);
         _data = new Object();
         _data.tabs = [];
         _activeTab = 0;
         _messages = [];
         _channels = [];
         _activeMode = 0;
      }
      
      public function prevTab() : void
      {
         --_activeTab;
         if(_activeTab == -1)
         {
            _activeTab = _data.tabs[_activeMode].length - 1;
         }
         if(this.textFieldName)
         {
            this.textFieldName.text = _data.tabs[_activeMode][_activeTab].name + ":";
            text_inpput.x = this.textFieldName.width - 2;
         }
      }
      
      override public function setNewAdress(param1:String) : void
      {
         var _loc2_:String = text_inpput.text;
         text_inpput.text = param1;
         text_inpput.addEventListener(Event.RENDER,this.onCC);
      }
      
      override public function srartMessage(param1:String) : void
      {
         text_inpput.text = param1;
         text_inpput.addEventListener(Event.RENDER,this.onCC);
      }
      
      override public function submitText(param1:Event = null) : void
      {
         if(text_inpput.text == "")
         {
            return;
         }
         var _loc2_:String = text_inpput.text;
         sendText();
         text_inpput.text = "";
         text_inpput.textField.text = "";
      }
      
      protected function onNewState(param1:Event = null) : void
      {
         text_inpput.removeEventListener(ComponentEvent.STATE_CHANGE,this.onNewState);
         this.moveCaret();
      }
      
      protected function updateChatData() : void
      {
         var _loc1_:int = 0;
         if(Boolean(_data.tabs[_activeMode]) && Boolean(_data.tabs[_activeMode][_activeTab]))
         {
            _loc1_ = int(_data.tabs[_activeMode][_activeTab].id);
            if(this.messageContainer)
            {
               this.messageContainer.clear();
               if(_messages[_loc1_])
               {
                  this.messageContainer.addText(_messages[_loc1_]);
               }
            }
            if(this.textFieldName)
            {
               this.textFieldName.text = _data.tabs[_activeMode][_activeTab].name + ":";
               text_inpput.x = this.textFieldName.width - 2;
            }
            return;
         }
      }
      
      protected function stop_enter_text(param1:FocusEvent = null) : void
      {
         if(param1.relatedObject != null && param1.relatedObject != text_inpput && !ignoreFocus || _isTyping && !ignoreFocus)
         {
            ExternalInterface.call("chat_enter_cancel");
            _isTyping = false;
         }
         ignoreFocus = false;
         this.messageContainer.resumeHideout();
      }
      
      protected function start_enter_text(param1:FocusEvent = null) : void
      {
         var _loc2_:int = 0;
         if(param1.relatedObject != null && !ignoreFocus)
         {
            ExternalInterface.call("chat_enter_start");
         }
         ignoreFocus = false;
         _isTyping = true;
         text_inpput.addEventListener(ComponentEvent.STATE_CHANGE,this.onNewState);
         trace("start_enter_text::");
         if(Boolean(_data.tabs[_activeMode]) && Boolean(_data.tabs[_activeMode][_activeTab]))
         {
            _loc2_ = int(_data.tabs[_activeMode][_activeTab].id);
            if(this.messageContainer)
            {
               this.messageContainer.showLastMessages();
               this.messageContainer.stopHideout();
            }
            return;
         }
      }
      
      protected function onCC(param1:Event) : void
      {
         this.moveCaret();
         text_inpput.removeEventListener(Event.RENDER,this.onCC);
      }
      
      protected function moveCaret() : void
      {
         text_inpput.textField.setSelection(text_inpput.textField.text.length,text_inpput.textField.text.length);
      }
      
      override protected function setStyleSheet() : void
      {
         this.messageContainer.styleSheet = _style;
      }
      
      override protected function addMessage(param1:String) : void
      {
         trace("addMessage",param1);
         this.messageContainer.addMessage(param1 + _nline);
      }
      
      public function test_message(param1:Object) : void
      {
         var _loc2_:String = this.get_styled_text(param1);
         trace("test_message::",_loc2_);
         this.addMessage(_loc2_);
      }
      
      protected function onLocal(param1:String) : void
      {
         text_inpput.defaultText = param1;
      }
      
      override protected function get_styled_text(param1:Object) : String
      {
         var _loc3_:String = null;
         var _loc4_:Boolean = false;
         var _loc5_:Boolean = false;
         var _loc2_:String = String(param1.color != undefined ? param1.color : getColor(param1.type));
         trace("get_styled_text",param1.color,param1.type,_loc2_,_data.name,param1.name);
         if(!param1.name)
         {
            return styled(param1.text,_loc2_);
         }
         if(_data.name == param1.name)
         {
            _loc3_ = Chat.PLAYER;
         }
         else
         {
            _loc4_ = param1.color != "Red";
            _loc5_ = param1.color == "Green";
            if(_loc5_)
            {
               _loc3_ = Chat.NICKNAME_SQUAD;
            }
            else
            {
               _loc3_ = _loc4_ ? Chat.NICKNAME : NICKNAME_ENEMY;
            }
         }
         return styled(param1.name + ":",_loc3_) + " " + styledChar(param1.text,"WhiteInGame");
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         text_inpput.addEventListener(KeyboardEvent.KEY_UP,checkInputKeyForSubmit,false,0,true);
         text_inpput.textField.addEventListener(FocusEvent.FOCUS_OUT,this.stop_enter_text,false,0,true);
         text_inpput.textField.addEventListener(FocusEvent.FOCUS_IN,this.start_enter_text,false,0,true);
         LocalizationData.addCallback(this.onLocal,"enter_chat_message");
      }
   }
}

