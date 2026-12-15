package survarium.menu
{
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import scaleform.clik.constants.InputValue;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.constants.NavigationCode;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ListItemRenderer;
   import scaleform.clik.controls.TileList;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.InputEvent;
   import scaleform.clik.ui.InputDetails;
   
   public class BindKeyRender extends ListItemRenderer
   {
      
      public var btn_key:Button;
      
      public var chk_toggle:Button;
      
      public var back:Sprite;
      
      protected var _enter_mode:Boolean = false;
      
      public function BindKeyRender()
      {
         super();
      }
      
      override public function set selected(param1:Boolean) : void
      {
         if(!_data)
         {
            return;
         }
         super.selected = param1;
         if(!param1)
         {
            this.btn_key.selected = false;
            this.btn_key.displayFocus = false;
            this.chk_toggle.displayFocus = false;
            this.btn_key.invalidateState();
            this.changeFocus();
         }
      }
      
      override public function set data(param1:Object) : void
      {
         if(!param1)
         {
            return;
         }
         if(param1.defKey == undefined)
         {
            param1.defKey = param1.key;
         }
         if(param1.defToggle == undefined)
         {
            param1.defToggle = param1.toggle;
         }
         _data = param1;
         if(param1.enter)
         {
            dispatchEvent(new Event(Event.CHANGE,true));
            this._enter_mode = false;
            param1.enter = false;
         }
         invalidate(InvalidationType.DATA);
      }
      
      override public function handleInput(param1:InputEvent) : void
      {
         if(param1.isDefaultPrevented())
         {
            return;
         }
         param1.preventDefault();
         var _loc2_:InputDetails = param1.details;
         var _loc3_:uint = _loc2_.controllerIndex;
         switch(_loc2_.navEquivalent)
         {
            case NavigationCode.ENTER:
               if(_loc2_.value == InputValue.KEY_DOWN)
               {
                  if(!this._enter_mode)
                  {
                     if(this.btn_key.displayFocus == true)
                     {
                        this.startKey(null);
                     }
                     else if(this.chk_toggle.displayFocus == true)
                     {
                        this.chk_toggle.selected = !this.chk_toggle.selected;
                        this.onCheckBox();
                     }
                  }
                  else
                  {
                     this.endKey();
                  }
                  param1.handled = true;
               }
               break;
            case NavigationCode.LEFT:
               if(_loc2_.value == InputValue.KEY_DOWN && this.chk_toggle.displayFocus == false && !this._enter_mode && this.chk_toggle.visible)
               {
                  this.btn_key.displayFocus = false;
                  this.chk_toggle.displayFocus = true;
                  param1.handled = true;
               }
               break;
            case NavigationCode.RIGHT:
               if(_loc2_.value == InputValue.KEY_DOWN && this.btn_key.displayFocus == false)
               {
                  this.btn_key.displayFocus = true;
                  this.chk_toggle.displayFocus = false;
                  param1.handled = true;
               }
               break;
            case NavigationCode.ESCAPE:
               if(_loc2_.value == InputValue.KEY_DOWN)
               {
                  this.endKey();
                  param1.handled = true;
               }
         }
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         preventAutosizing = true;
         constraintsDisabled = true;
         textField.tabEnabled = textField.mouseEnabled = false;
         this.btn_key.enabled = enabled;
         this.btn_key.autoRepeat = false;
         this.btn_key.focusable = false;
         this.btn_key.focusTarget = this;
         this.btn_key.tabEnabled = false;
         this.btn_key.mouseEnabled = true;
         this.chk_toggle.enabled = enabled;
         this.chk_toggle.autoRepeat = false;
         this.chk_toggle.focusTarget = this;
         this.chk_toggle.tabEnabled = false;
         this.chk_toggle.mouseEnabled = true;
         mouseChildren = true;
         textField.mouseEnabled = false;
         this.back.mouseEnabled = false;
         addEventListener(MouseEvent.DOUBLE_CLICK,this.startKey);
         this.btn_key.addEventListener(MouseEvent.CLICK,this.startKey);
         this.chk_toggle.addEventListener(ButtonEvent.CLICK,this.onCheckBox);
      }
      
      override protected function changeFocus() : void
      {
         if(Boolean(_focused) || _displayFocus)
         {
            setState("focused");
         }
         else
         {
            setState("default");
         }
         if(_displayFocus)
         {
            setState("over");
            this.btn_key.selected = true;
            this.btn_key.displayFocus = true;
         }
         else
         {
            setState("up");
            this.btn_key.displayFocus = false;
         }
      }
      
      override protected function updateText() : void
      {
         mouseChildren = false;
         if(!data)
         {
            return;
         }
         textField.text = data.label;
         if(isInvalid(InvalidationType.DATA))
         {
            this.btn_key.label = data.key;
            this.btn_key.gotoAndStop("up_k");
         }
         if(_data.toggle == undefined)
         {
            this.chk_toggle.visible = false;
         }
         else
         {
            this.chk_toggle.visible = true;
            this.chk_toggle.selected = _data.toggle;
         }
         this.btn_key.enabled = _data.type != 0;
      }
      
      protected function startKey(param1:Event) : void
      {
         if(!this.btn_key.enabled)
         {
            return;
         }
         this.btn_key.gotoAndStop("down_k");
         ExternalInterface.call("start_bind_key",data.action_id);
         this.btn_key.label = Settings.get_label("bind_text");
         this._enter_mode = true;
         stage.addEventListener(Event.CANCEL,this.onMe,true);
      }
      
      protected function onMe(param1:Event = null) : void
      {
         this.endKey();
      }
      
      protected function endKey(param1:Event = null) : void
      {
         var _loc2_:TileList = null;
         if(this._enter_mode == false)
         {
            return;
         }
         if(stage)
         {
            stage.removeEventListener(Event.CANCEL,this.onMe);
         }
         if(_loc2_)
         {
            stage.focus = _loc2_;
            _loc2_.selectedIndex = index;
         }
         if(Boolean(data) && data.key == undefined)
         {
            data.key = "LOL";
         }
         if(data)
         {
            ExternalInterface.call("end_bind_key",index,data.name);
            this.btn_key.gotoAndStop("up_k");
            this.btn_key.label = data.key;
         }
         _loc2_ = this.parent.parent as TileList;
         dispatchEvent(new Event(Event.CHANGE,true));
         this._enter_mode = false;
      }
      
      protected function onCheckBox(param1:ButtonEvent = null) : void
      {
         _data.toggle = this.chk_toggle.selected;
         dispatchEvent(new Event(Event.CHANGE,true));
      }
   }
}

