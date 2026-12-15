package survarium.char
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.FocusEvent;
   import flash.events.KeyboardEvent;
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.controls.Button;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.layout.LayoutData;
   
   public class EnterName extends UIComponent
   {
      
      protected var _onAdded:Boolean = false;
      
      public var findSign:MovieClip;
      
      public var panel_back:MovieClip;
      
      public var btn_find2:Button;
      
      public var textField:TextField;
      
      public var textField_error:TextField;
      
      public var backgrond:MovieClip;
      
      public var btn_set:Button;
      
      public var btn_cancel:Button;
      
      public function EnterName()
      {
         super();
         layoutData = new LayoutData();
         layoutData.alignV = "center";
         layoutData.alignH = "center";
         layoutData.offsetH = 0;
         layoutData.offsetV = 0;
      }
      
      override protected function configUI() : void
      {
         this.backgrond.mouseEnabled = false;
         focusable = false;
         this.btn_find2.addEventListener(ButtonEvent.CLICK,this.findButtonClick);
         this.btn_set.addEventListener(ButtonEvent.CLICK,this.findButtonClick);
         this.btn_cancel.addEventListener(ButtonEvent.CLICK,this.closeButtonClick);
         this.textField.addEventListener(FocusEvent.FOCUS_IN,this.onStartEnter);
         this.textField.addEventListener(FocusEvent.FOCUS_OUT,this.onLostEnter);
         this.textField.addEventListener(KeyboardEvent.KEY_DOWN,this.keyDownHandler);
         stage.addEventListener(MouseEvent.MOUSE_DOWN,this.onStageClick);
      }
      
      protected function onStageClick(param1:MouseEvent) : void
      {
         if(!stage)
         {
            return;
         }
         if(stage.focus === this)
         {
            return;
         }
         if(this.contains(param1.target as DisplayObject))
         {
            return;
         }
         if(param1.currentTarget == this || param1.target == this)
         {
            param1.stopImmediatePropagation();
         }
         else
         {
            this.closeButtonClick();
         }
      }
      
      internal function onLostEnter(param1:FocusEvent) : void
      {
         if(this.textField.text == "")
         {
            this.textField.addEventListener(FocusEvent.FOCUS_IN,this.onStartEnter);
            this.textField.text = "Введите имя игрока";
         }
      }
      
      internal function onStartEnter(param1:FocusEvent) : void
      {
         this.textField.removeEventListener(FocusEvent.FOCUS_IN,this.onStartEnter);
         this.textField.text = "";
      }
      
      internal function resetListener(param1:Event) : void
      {
         this._onAdded = true;
         stage.addEventListener(MouseEvent.MOUSE_DOWN,this.onStageClick);
      }
      
      internal function closeButtonClick(param1:ButtonEvent = null) : void
      {
         stage.removeEventListener(MouseEvent.MOUSE_DOWN,this.onStageClick);
         addEventListener(Event.ADDED_TO_STAGE,this.resetListener);
         parent.removeChild(this);
      }
      
      internal function findButtonClick(param1:ButtonEvent) : void
      {
         this.requestNameChange(this.textField.text);
      }
      
      internal function keyDownHandler(param1:KeyboardEvent) : void
      {
         if(param1.keyCode == 13)
         {
            this.requestNameChange(this.textField.text);
         }
      }
      
      public function requestNameChange(param1:String) : void
      {
         this.findSign.gotoAndStop(2);
         ExternalInterface.call("try_change_name",param1);
      }
   }
}

