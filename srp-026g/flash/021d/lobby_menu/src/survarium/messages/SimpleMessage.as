package survarium.messages
{
   import flash.events.Event;
   import scaleform.clik.core.UIComponent;
   import scaleform.gfx.FocusManager;
   
   public class SimpleMessage extends UIComponent
   {
      
      protected var _closeCallback:Function;
      
      protected var _id:int;
      
      protected var _data:Object;
      
      public function SimpleMessage()
      {
         super();
         addEventListener(Event.REMOVED_FROM_STAGE,this.onClose,false,0,true);
      }
      
      public function setMessageData(param1:int, param2:Object) : void
      {
         trace("setMessageDat::",param1,param2);
         this._id = param1;
         this._data = param2;
         invalidateData();
      }
      
      public function onClose(param1:Event) : void
      {
         FocusManager.setModalClip(null);
         removeEventListener(Event.REMOVED_FROM_STAGE,this.onClose);
         if(this._closeCallback is Function)
         {
            this._closeCallback(this._id);
         }
      }
   }
}

